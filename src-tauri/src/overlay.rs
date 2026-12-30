//! Étapes de la dictée, annoncées à l'interface.

use crate::target::ActiveApp;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum View {
    Idle,
    Listening {
        app: Option<ActiveApp>,
    },
    Transcribing {
        app: Option<ActiveApp>,
    },
    Done {
        app: Option<ActiveApp>,
        text: String,
        words: usize,
        pasted: bool,
    },
    Loop {
        app: Option<ActiveApp>,
        text: String,
        raw: String,
        words: usize,
        removed: usize,
        pasted: bool,
    },
    /// `screen` : l'écran de Vox qui permet de corriger le problème.
    Error {
        app: Option<ActiveApp>,
        message: String,
        hint: String,
        screen: &'static str,
    },
}

pub fn show(app: &AppHandle, view: View) {
    let _ = app.emit("dictation", view);
}

pub fn level(app: &AppHandle, level: f32) {
    let _ = app.emit("level", level);
}
