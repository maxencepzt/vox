//! Le texte affiché dans la petite fenêtre pendant que l'utilisateur parle.
//! Il ne sert qu'à l'affichage : à la fin, `dictation.rs` transcrit tout l'enregistrement, et c'est ce texte qui est collé.

use crate::{
    audio::{self, Listener, RATE},
    dictionary,
    engine::Engine,
    models::Kind,
    overlay,
    settings::Settings,
    state::state,
    text,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::AppHandle;
use transcribe_rs::TranscribeError;

/// Repos entre deux passes. Plus court, deux passes entendent presque le même son et confirment des mots faux.
const EVERY: Duration = Duration::from_millis(300);
/// En dessous, le modèle invente des mots.
const SHORTEST: usize = RATE / 2;
/// Sans pause, la phrase est coupée là : une passe dure autant que le collage peut attendre.
const LONGEST: usize = 12 * RATE;
/// Où chercher la coupure. Court : les mots qui suivent ne sont pas encore affichés.
const SEARCH: usize = 3 * RATE / 2;

/// Le fil qui écoute. Il s'arrête quand cette valeur est libérée, au plus tard après la passe en cours.
pub struct Live(Arc<AtomicBool>);

impl Drop for Live {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Rien si l'option est coupée, ou si le modèle est trop lent : Cohere retarderait le collage de près de deux secondes.
pub fn start(app: &AppHandle, listener: Listener, model: &str, settings: &Settings) -> Option<Live> {
    let (kind, _) = state(app).models.locate(model)?;
    if !settings.live_text || kind != Kind::Parakeet {
        return None;
    }
    let over = Arc::new(AtomicBool::new(false));
    let live = Live(over.clone());
    let (app, model, settings) = (app.clone(), model.to_owned(), settings.clone());
    std::thread::spawn(move || {
        if let Err(e) = run(&app, &listener, &model, &settings, &over) {
            eprintln!("texte en direct : {e}");
        }
    });
    Some(live)
}

fn run(
    app: &AppHandle,
    listener: &Listener,
    model: &str,
    settings: &Settings,
    over: &AtomicBool,
) -> Result<(), String> {
    let state = state(app);
    let mut heard = Heard::default();
    let mut start = 0;
    loop {
        std::thread::sleep(EVERY);
        if over.load(Ordering::Relaxed) {
            return Ok(());
        }
        // Occupé ou pas encore chargé : on retente à la passe suivante, sans jamais faire la queue.
        let Some(mut engine) = state.engine_if_free(model) else { continue };
        // Le retard pris en attendant se rattrape en plusieurs passes : une seule ferait attendre le collage.
        let samples = listener.since(start, LONGEST + RATE)?;
        if samples.len() < SHORTEST {
            continue;
        }
        if over.load(Ordering::Relaxed) {
            return Ok(());
        }
        let (words, end) = listen(&mut engine, &samples, settings.language.as_deref()).map_err(|e| e.to_string())?;
        drop(engine);
        if over.load(Ordering::Relaxed) {
            return Ok(());
        }
        start += listener.position(end.unwrap_or(0));
        if let Some(words) = heard.add(&words, end.is_some()) {
            overlay::heard(app, &polish(&words, settings));
        }
    }
}

/// Une passe sur la phrase en cours. Répond aussi où elle finit, si elle est finie.
fn listen(
    engine: &mut Engine,
    samples: &[f32],
    language: Option<&str>,
) -> Result<(String, Option<usize>), TranscribeError> {
    let end = if audio::ends_with_pause(samples) {
        Some(samples.len())
    } else if samples.len() > LONGEST {
        Some(audio::quietest(samples, samples.len() - SEARCH..samples.len()))
    } else {
        None
    };
    let sentence = &samples[..end.unwrap_or(samples.len())];
    if audio::is_silent(sentence) {
        return Ok((String::new(), end));
    }
    Ok((engine.transcribe(sentence, language)?, end))
}

/// Le même nettoyage qu'à la fin, sans la relecture ni le curseur.
fn polish(words: &str, settings: &Settings) -> String {
    let words = dictionary::replace(&dictionary::correct(words, &settings.words), &settings.replacements);
    let french = text::language(&words, settings.language.as_deref()) == Some("fr");
    text::punctuate(&words, french)
}

/// Les mots déjà sûrs. Un modèle invente la fin d'une phrase coupée (« dans Photoshop, une page de photos ») :
/// un mot n'est montré que si deux passes de suite l'ont entendu.
#[derive(Default)]
struct Heard {
    /// Les phrases finies.
    settled: Vec<String>,
    /// La passe précédente, sur la phrase en cours.
    last: Vec<String>,
    shown: usize,
}

impl Heard {
    /// Répond le texte à montrer. Rien s'il est plus court qu'avant : un mot affiché ne disparaît pas.
    fn add(&mut self, text: &str, finished: bool) -> Option<String> {
        let words: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let sure = if finished {
            words.len()
        } else {
            self.last.iter().zip(&words).take_while(|(a, b)| text::key(a) == text::key(b)).count()
        };
        let heard: Vec<&str> = self.settled.iter().chain(&words[..sure]).map(String::as_str).collect();
        let (count, heard) = (heard.len(), heard.join(" "));
        if finished {
            self.settled.extend(words);
            self.last.clear();
        } else {
            self.last = words;
        }
        if count < self.shown || count == 0 {
            return None;
        }
        self.shown = count;
        Some(heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Store;
    use std::path::Path;

    #[test]
    fn a_word_shows_once_heard_twice() {
        let mut heard = Heard::default();
        assert_eq!(heard.add("Deux maquettes dans photo.", false), None);
        assert_eq!(heard.add("Deux maquettes dans Photoshop, une page", false).as_deref(), Some("Deux maquettes dans"));
        let shown = heard.add("Deux maquettes dans Photoshop, une claire.", false);
        assert_eq!(shown.as_deref(), Some("Deux maquettes dans Photoshop, une"));
    }

    #[test]
    fn a_finished_sentence_stays_and_nothing_shown_goes_away() {
        let mut heard = Heard::default();
        assert_eq!(heard.add("Ça te va?", true).as_deref(), Some("Ça te va?"));
        assert_eq!(heard.add("Je", false).as_deref(), Some("Ça te va?"));
        assert_eq!(heard.add("Je viens", false).as_deref(), Some("Ça te va? Je"));
        assert_eq!(heard.add("Tu viens", false), None);
    }

    /// Test manuel, qui rejoue un enregistrement comme s'il était dicté :
    /// `VOX_TEST_MODELS=<dossier> VOX_TEST_WAV=<wav 16 kHz mono> cargo test --release live -- --ignored --nocapture`
    #[test]
    #[ignore = "demande des modèles téléchargés"]
    fn live_text_follows_the_voice_and_matches_the_final_one() {
        let store = Store::new(std::env::var("VOX_TEST_MODELS").unwrap().into()).unwrap();
        let samples =
            transcribe_rs::audio::read_wav_samples(Path::new(&std::env::var("VOX_TEST_WAV").unwrap())).unwrap();
        let (kind, path) = store.locate("parakeet-v3").unwrap();
        let mut engine = Engine::default();
        engine.load("parakeet-v3", kind, &path).unwrap();
        let (mut heard, mut start, mut now) = (Heard::default(), 0, RATE / 2);
        let (mut shown, mut slowest) = (String::new(), Duration::ZERO);
        while now < samples.len() {
            let begin = std::time::Instant::now();
            let (words, end) = listen(&mut engine, &samples[start..now], Some("fr")).unwrap();
            let took = begin.elapsed();
            slowest = slowest.max(took);
            start += end.unwrap_or(0);
            if let Some(words) = heard.add(&words, end.is_some()) {
                println!("{:>5.1} s {}", now as f32 / RATE as f32, polish(&words, &Settings::default()));
                shown = words;
            }
            now += ((EVERY + took).as_secs_f32() * RATE as f32) as usize;
        }
        let whole = engine.transcribe(&samples, Some("fr")).unwrap();
        println!("passe la plus longue : {slowest:?}\nfinal : {whole}");
        let keys = |text: &str| text.split_whitespace().map(text::key).collect::<Vec<_>>();
        let (shown, whole) = (keys(&shown), keys(&whole));
        let same = shown.iter().zip(&whole).take_while(|(a, b)| a == b).count();
        println!("{same} mots identiques au final, sur {} montrés et {} en tout", shown.len(), whole.len());
        assert!(same * 10 >= whole.len() * 8);
    }
}
