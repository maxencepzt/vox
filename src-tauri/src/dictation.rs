//! Déroulé d'une dictée : écouter, transcrire, nettoyer, coller.
//! Tout se passe sur un seul fil, qui possède le micro et le presse-papiers.

use crate::{
    audio::{self, Recording},
    cleanup::{self, Cleaner},
    cursor::{self, Around},
    dictionary,
    history::{self, Phrase},
    live::{self, Live},
    models::CLEANUP,
    overlay::{self, View},
    settings::Settings,
    state::{said, state},
    target::{ActiveApp, Outcome, Paster, active_app},
    text,
};
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};

/// En dessous, c'est un appui involontaire.
const SHORTEST: f32 = 0.3;
// shortcut: tout l'enregistrement reste en mémoire, environ 11 Mo par minute,
// à écrire sur le disque si on veut dicter plus longtemps.
const LONGEST: f32 = 15.0 * 60.0;
/// Un appui plus court laisse l'écoute ouverte : elle finit à l'appui suivant.
const TAP: Duration = Duration::from_millis(400);
const LEVEL_EVERY: Duration = Duration::from_millis(60);

pub enum Order {
    ShortcutPressed,
    ShortcutReleased,
    /// Les touches servaient en fait au raccourci d'une autre app.
    #[cfg_attr(not(target_os = "macos"), expect(dead_code))]
    ShortcutCancelled,
    /// Bouton de l'app : essaie un modèle précis, ou celui des réglages.
    Button {
        model: Option<String>,
    },
    Copy(String, Sender<Result<(), String>>),
    Hide(Duration),
    /// Attend la fin de la dictée en cours, texte collé compris.
    WhenIdle(Box<dyn FnOnce() + Send>),
}

pub struct Dictation(Sender<Order>);

impl Dictation {
    pub fn send(&self, order: Order) {
        let _ = self.0.send(order);
    }

    /// Copie un texte et attend le résultat.
    pub fn copy(&self, text: String) -> Result<(), String> {
        let (sender, answer) = channel();
        self.send(Order::Copy(text, sender));
        answer.recv().unwrap_or_else(|e| Err(e.to_string())).map_err(said("Texte non copié"))
    }
}

struct Session {
    recording: Recording,
    app: Option<ActiveApp>,
    model: String,
    settings: Settings,
    live: Option<Live>,
    /// Une dictée lancée depuis Vox n'a pas d'app où coller : elle copie.
    paste: bool,
    /// Le modèle de relecture, chargé pendant que l'utilisateur parle. Il occupe 2 Go : la dictée finie, il est libéré.
    cleaner: Option<JoinHandle<cleanup::Answer<Cleaner>>>,
}

struct Failure {
    message: &'static str,
    hint: String,
    screen: &'static str,
}

pub fn start(app: &AppHandle) {
    let (sender, orders) = channel();
    app.manage(Dictation(sender));
    let app = app.clone();
    std::thread::spawn(move || run(&app, &orders));
}

fn run(app: &AppHandle, orders: &Receiver<Order>) {
    let mut paster = None;
    let mut session: Option<Session> = None;
    let mut hide_at: Option<Instant> = None;
    // Le deuxième appui finit la dictée au relâchement, sinon la touche gênerait le collage.
    let mut ending = false;
    let mut pressed = Instant::now();
    let mut next: Option<Order> = None;
    let mut waiting = Vec::new();
    loop {
        if session.is_none() {
            waiting.drain(..).for_each(|job: Box<dyn FnOnce() + Send>| job());
        }
        let wait = match (&session, hide_at) {
            (Some(_), _) => LEVEL_EVERY,
            (None, Some(at)) => at.saturating_duration_since(Instant::now()),
            (None, None) => Duration::MAX,
        };
        let order = match next.take().map_or_else(|| orders.recv_timeout(wait), Ok) {
            Ok(order) => Some(order),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let hold = state(app).settings().hold;
        if let Some(Order::WhenIdle(job)) = order {
            waiting.push(job);
            continue;
        }
        let (begin, end) = match &order {
            Some(Order::Copy(text, answer)) => {
                let _ = answer.send(copy(&mut paster, text));
                (false, false)
            }
            Some(Order::Hide(after)) => {
                hide_at = Some(Instant::now() + *after);
                (false, false)
            }
            Some(Order::ShortcutPressed) => {
                pressed = Instant::now();
                ending = session.is_some();
                (session.is_none(), false)
            }
            Some(Order::ShortcutReleased) => {
                (false, ending || session.as_ref().is_some_and(|s| s.paste) && release_ends(hold, pressed.elapsed()))
            }
            Some(Order::ShortcutCancelled) => {
                // L'appui qui vient de lancer la dictée ne lui était pas destiné. Une dictée déjà en cours continue.
                if !ending && session.take().is_some() {
                    hide_at = Some(Instant::now());
                }
                ending = false;
                (false, false)
            }
            Some(Order::Button { .. }) => (session.is_none(), session.is_some()),
            Some(Order::WhenIdle(_)) | None => {
                let over = |s: &Session| s.recording.is_lost() || s.recording.seconds() > LONGEST;
                (false, session.as_ref().is_some_and(over))
            }
        };
        if begin {
            let button = match order {
                Some(Order::Button { model }) => Some(model),
                _ => None,
            };
            hide_at = None;
            match listen(app, button) {
                Ok(started) => session = Some(started),
                Err(failure) => hide_at = Some(fail(app, None, failure)),
            }
        } else if end && let Some(session) = session.take() {
            ending = false;
            let target = session.app.clone();
            hide_at = Some(match finish(app, session, &mut paster) {
                Ok(at) => at,
                Err(failure) => fail(app, target, failure),
            });
            // Pendant la transcription : les copies comptent, et une touche encore maintenue lance la dictée suivante.
            let mut held = false;
            for order in orders.try_iter() {
                match order {
                    Order::Copy(text, answer) => drop(answer.send(copy(&mut paster, &text))),
                    Order::ShortcutPressed => held = hold,
                    Order::ShortcutReleased | Order::ShortcutCancelled => held = false,
                    Order::WhenIdle(job) => waiting.push(job),
                    Order::Button { .. } | Order::Hide(_) => {}
                }
            }
            next = held.then_some(Order::ShortcutPressed);
        } else if let Some(session) = &session {
            overlay::level(app, session.recording.level());
        } else if hide_at.is_some_and(|at| at <= Instant::now()) {
            hide_at = None;
            overlay::show(app, View::Idle);
        }
    }
}

/// Un appui court laisse les mains libres, un appui long finit la dictée quand on relâche.
fn release_ends(hold: bool, pressed_for: Duration) -> bool {
    hold && pressed_for >= TAP
}

/// Le presse-papiers, ouvert au premier besoin et gardé ensuite.
fn clipboard(paster: &mut Option<Paster>) -> Result<&mut Paster, String> {
    if paster.is_none() {
        *paster = Some(Paster::new()?);
    }
    paster.as_mut().ok_or_else(String::new)
}

fn copy(paster: &mut Option<Paster>, text: &str) -> Result<(), String> {
    clipboard(paster)?.copy(text)
}

fn fail(app: &AppHandle, target: Option<ActiveApp>, Failure { message, hint, screen }: Failure) -> Instant {
    overlay::show(app, View::Error { app: target, message: message.into(), hint, screen });
    Instant::now() + Duration::from_secs(6)
}

/// `button` : la dictée vient de l'app, avec ou sans modèle imposé.
fn listen(app: &AppHandle, button: Option<Option<String>>) -> Result<Session, Failure> {
    let settings = state(app).settings();
    let from_button = button.is_some();
    let model = button.flatten().or(settings.model.clone());
    let Some(model) = model.filter(|id| state(app).models.locate(id).is_some()) else {
        let hint = "Télécharge un modèle pour dicter.".into();
        return Err(Failure { message: "Aucun modèle", hint, screen: "models" });
    };
    let target = if from_button { None } else { active_app() };
    let recording = Recording::start(settings.microphone.as_deref()).map_err(|e| Failure {
        message: "Micro indisponible",
        hint: e,
        screen: "settings",
    })?;
    // Charge le modèle pendant que l'utilisateur parle.
    let (handle, id) = (app.clone(), model.clone());
    std::thread::spawn(move || {
        drop(state(&handle).engine_with(&id));
    });
    if !from_button {
        std::thread::spawn(cursor::prepare);
    }
    let cleaner = state(app).models.locate(CLEANUP).filter(|_| settings.cleanup);
    let cleaner = cleaner.map(|(_, path)| std::thread::spawn(move || Cleaner::load(&path)));
    overlay::show(app, View::Listening { app: target.clone() });
    let live = live::start(app, recording.listener(), &model, &settings);
    Ok(Session { recording, live, paste: !from_button, app: target, model, settings, cleaner })
}

/// Répond l'heure à laquelle cacher l'affichage.
fn finish(app: &AppHandle, session: Session, paster: &mut Option<Paster>) -> Result<Instant, Failure> {
    let Session { recording, live, app: target, model, settings, paste, cleaner } = session;
    // Avant tout le reste : la transcription finale a besoin du modèle.
    drop(live);
    let (seconds, lost) = (recording.seconds(), recording.is_lost());
    if seconds < SHORTEST {
        return Ok(Instant::now());
    }
    overlay::show(app, View::Transcribing { app: target.clone() });
    let microphone = |hint: String| Failure { message: "Aucun son reçu", hint, screen: "settings" };
    let samples = recording.finish().map_err(microphone)?;
    if audio::is_silent(&samples) {
        return Err(microphone("Ton micro a l'air coupé.".into()));
    }
    let engine = |hint: String| Failure { message: "Transcription impossible", hint, screen: "models" };
    let raw = state(app)
        .engine_with(&model)
        .and_then(|mut e| e.transcribe(&samples, settings.language.as_deref()).map_err(|e| e.to_string()))
        .map_err(engine)?;
    let (text, removed) = if settings.collapse_loops { text::collapse_loops(&raw) } else { (raw.clone(), 0) };
    let text = dictionary::replace(&dictionary::correct(&text, &settings.words), &settings.replacements);
    if text.is_empty() {
        let hint = "Parle un peu plus près du micro.".into();
        return Err(Failure { message: "Rien entendu", hint, screen: "settings" });
    }
    let language = text::language(&text, settings.language.as_deref());
    let around = if paste { cursor::around() } else { None }.unwrap_or_default();
    let cleaner = cleaner.filter(|_| language.is_some_and(|language| cleanup::LANGUAGES.contains(&language)));
    let cleaned = cleaner.and_then(|cleaner| clean(cleaner, &text, &around));
    let changed = cleaned.as_ref().is_some_and(|cleaned| *cleaned != text);
    let french = language == Some("fr");
    // Le modèle de relecture connaît déjà le texte autour du curseur : il ne manque que les espaces.
    let (text, fitted) = match cleaned {
        Some(cleaned) => {
            let text = text::punctuate(&cleaned, french);
            (text.clone(), cursor::space(&text, &around))
        }
        None => {
            let text = text::punctuate(&text, french);
            (text.clone(), cursor::fit(&text, &around, &settings.words))
        }
    };
    let words = text::count_words(&text);
    let outcome = if paste {
        // Un collage raté laisse quand même le texte dans le presse-papiers.
        clipboard(paster).and_then(|p| p.paste(app, &fitted, || overlay::show(app, View::Idle))).or_else(|e| {
            eprintln!("collage : {e}");
            copy(paster, &text).map(|()| Outcome::NoField)
        })
    } else {
        copy(paster, &text).map(|()| Outcome::NoField)
    };
    let phrase = Phrase {
        id: 0,
        at: String::new(),
        app: target.as_ref().map(|app| app.name.clone()),
        text: text.clone(),
        raw: (removed > 0 || changed).then(|| raw.clone()),
        removed: removed as u32,
        words: words as u32,
        seconds,
        model,
    };
    let recorded = history::record(&mut state(app).db(), target.as_ref(), &phrase, settings.keep_days);
    match recorded {
        Ok(()) => drop(app.emit("phrases", ())),
        Err(e) => eprintln!("historique : {e}"),
    }
    let outcome = outcome.map_err(|hint| Failure { message: "Texte non copié", hint, screen: "history" })?;
    let pasted = outcome == Outcome::Pasted;
    if lost {
        let hint = format!("Le début de ta dictée est {}.", if pasted { "collé" } else { "copié" });
        return Err(Failure { message: "Micro débranché", hint, screen: "settings" });
    }
    // Le texte est à sa place : rien à montrer.
    if pasted {
        return Ok(Instant::now());
    }
    let view = if removed > 0 {
        View::Loop { app: target, text, raw, removed }
    } else {
        View::Done { app: target, text, forbidden: outcome == Outcome::Forbidden }
    };
    overlay::show(app, view);
    Ok(Instant::now() + Duration::from_secs(30))
}

/// Une relecture ratée ne doit jamais coûter la dictée : on garde alors le texte d'origine.
fn clean(cleaner: JoinHandle<cleanup::Answer<Cleaner>>, text: &str, around: &Around) -> Option<String> {
    let cleaned = cleaner.join().unwrap_or_else(|_| Err("chargement interrompu".into()));
    cleaned.and_then(|mut cleaner| cleaner.clean(text, around)).unwrap_or_else(|e| {
        eprintln!("relecture : {e}");
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tap_keeps_listening_and_a_long_press_ends_on_release() {
        let [tap, long] = [120, 2000].map(Duration::from_millis);
        assert!(!release_ends(true, tap));
        assert!(release_ends(true, long));
        assert!(!release_ends(false, long));
    }
}
