//! Déroulé d'une dictée : écouter, transcrire, nettoyer, coller.
//! Tout se passe sur un seul fil, qui possède le micro et le presse-papiers.

use crate::{
    audio::{self, Recording},
    dictionary,
    history::{self, Phrase},
    overlay::{self, View},
    settings::Settings,
    state::state,
    target::{ActiveApp, Paster, active_app},
    text,
};
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};

/// En dessous, c'est un appui involontaire.
const SHORTEST: f32 = 0.3;
// shortcut: tout l'enregistrement reste en mémoire, environ 11 Mo par minute,
// à écrire sur le disque si on veut dicter plus longtemps.
const LONGEST: f32 = 15.0 * 60.0;
const LEVEL_EVERY: Duration = Duration::from_millis(60);

pub enum Order {
    ShortcutPressed,
    ShortcutReleased,
    /// Bouton de l'app : essaie un modèle précis, ou celui des réglages.
    Button {
        model: Option<String>,
    },
    Copy(String),
}

pub struct Dictation(Sender<Order>);

impl Dictation {
    pub fn send(&self, order: Order) {
        let _ = self.0.send(order);
    }
}

struct Session {
    recording: Recording,
    app: Option<ActiveApp>,
    model: String,
    settings: Settings,
    /// Une dictée lancée depuis Vox n'a pas d'app où coller : elle copie.
    paste: bool,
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
    let mut paster = Paster::new().map_err(|e| eprintln!("presse-papiers : {e}")).ok();
    let mut session: Option<Session> = None;
    let mut hide_at: Option<Instant> = None;
    loop {
        let wait = match (&session, hide_at) {
            (Some(_), _) => LEVEL_EVERY,
            (None, Some(at)) => at.saturating_duration_since(Instant::now()),
            (None, None) => Duration::MAX,
        };
        let order = match orders.recv_timeout(wait) {
            Ok(order) => Some(order),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let hold = state(app).settings().hold;
        let (begin, end) = match &order {
            Some(Order::Copy(text)) => {
                if let Some(paster) = &mut paster {
                    let _ = paster.copy(text);
                }
                (false, false)
            }
            Some(Order::ShortcutPressed) => (session.is_none(), session.is_some() && !hold),
            Some(Order::ShortcutReleased) => (false, hold && session.as_ref().is_some_and(|s| s.paste)),
            Some(Order::Button { .. }) => (session.is_none(), session.is_some()),
            None => (false, session.as_ref().is_some_and(|s| s.recording.seconds() > LONGEST)),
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
            let target = session.app.clone();
            hide_at = Some(match finish(app, session, paster.as_mut()) {
                Ok(at) => at,
                Err(failure) => fail(app, target, failure),
            });
            // Les appuis reçus pendant la transcription visaient l'ancienne dictée.
            while orders.try_recv().is_ok() {}
        } else if let Some(session) = &session {
            overlay::level(app, session.recording.level());
        } else if hide_at.is_some_and(|at| at <= Instant::now()) {
            hide_at = None;
            overlay::show(app, View::Idle);
        }
    }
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
        let _ = load(&handle, &id);
    });
    overlay::show(app, View::Listening { app: target.clone() });
    Ok(Session { recording, paste: !from_button, app: target, model, settings })
}

fn load(app: &AppHandle, model: &str) -> Result<(), String> {
    let state = state(app);
    let (kind, path) = state.models.locate(model).ok_or("Modèle introuvable")?;
    state.engine().load(model, kind, &path).map_err(|e| e.to_string())
}

/// Répond l'heure à laquelle cacher l'affichage.
fn finish(app: &AppHandle, session: Session, paster: Option<&mut Paster>) -> Result<Instant, Failure> {
    let Session { recording, app: target, model, settings, paste } = session;
    let seconds = recording.seconds();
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
    load(app, &model).map_err(engine)?;
    let raw =
        state(app).engine().transcribe(&samples, settings.language.as_deref()).map_err(|e| engine(e.to_string()))?;
    let (text, removed) = if settings.collapse_loops { text::collapse_loops(&raw) } else { (raw.clone(), 0) };
    let text = dictionary::replace(&dictionary::correct(&text, &settings.words), &settings.replacements);
    if text.is_empty() {
        let hint = "Parle un peu plus près du micro.".into();
        return Err(Failure { message: "Rien entendu", hint, screen: "settings" });
    }
    let words = text::count_words(&text);
    let mut pasted = false;
    if let Some(paster) = paster {
        pasted = paste && paster.paste(&text).map_err(|e| eprintln!("collage : {e}")).is_ok();
        if !paste {
            let _ = paster.copy(&text);
        }
    }
    let phrase = Phrase {
        id: 0,
        at: String::new(),
        app: target.as_ref().map(|app| app.name.clone()),
        text: text.clone(),
        raw: (removed > 0).then(|| raw.clone()),
        removed: removed as u32,
        words: words as u32,
        seconds,
        model,
    };
    match history::record(&mut state(app).db(), target.as_ref(), &phrase, settings.keep_days) {
        Ok(()) => drop(app.emit("phrases", ())),
        Err(e) => eprintln!("historique : {e}"),
    }
    let (view, visible) = if removed > 0 {
        (View::Loop { app: target, text, raw, words, removed, pasted }, 6)
    } else {
        (View::Done { app: target, text, words, pasted }, if pasted { 2 } else { 4 })
    };
    overlay::show(app, view);
    Ok(Instant::now() + Duration::from_secs(visible))
}
