//! Réglages de l'utilisateur, enregistrés en un seul bloc.

use serde::{Deserialize, Serialize};

pub const KEY: &str = "settings";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Display {
    Panel,
    Notch,
    Island,
    Capsule,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Modèle utilisé pour dicter.
    pub model: Option<String>,
    /// Bloque toute connexion, y compris le téléchargement de modèles.
    pub offline: bool,
    pub shortcut: String,
    /// Le raccourci tel qu'il est écrit sur le clavier de l'utilisateur.
    pub shortcut_label: String,
    /// Relâcher un raccourci gardé enfoncé finit la dictée. Sinon, seul un deuxième appui la finit.
    pub hold: bool,
    pub display: Display,
    /// Vide : le micro par défaut du système.
    pub microphone: Option<String>,
    /// Vide : le modèle devine la langue.
    pub language: Option<String>,
    pub collapse_loops: bool,
    /// Écrit les mots dans la petite fenêtre pendant que l'utilisateur parle.
    pub live_text: bool,
    /// Fait relire chaque dictée par le modèle de relecture.
    pub cleanup: bool,
    /// Jours pendant lesquels une phrase est gardée. 0 : jamais, vide : toujours.
    pub keep_days: Option<u32>,
    pub words: Vec<String>,
    /// Mots par minute au clavier, pour calculer le temps gagné.
    pub typing_speed: u32,
    pub replacements: Vec<Replacement>,
}

impl Default for Settings {
    fn default() -> Self {
        let (shortcut, shortcut_label) = if cfg!(target_os = "macos") {
            ("Alt+Space", "⌥ Espace")
        } else {
            ("Control+Shift+Space", "Ctrl Maj Espace")
        };
        Self {
            model: None,
            offline: false,
            shortcut: shortcut.into(),
            shortcut_label: shortcut_label.into(),
            hold: true,
            display: Display::Panel,
            microphone: None,
            language: Some("fr".into()),
            collapse_loops: true,
            live_text: false,
            cleanup: false,
            keep_days: Some(30),
            words: Vec::new(),
            typing_speed: 40,
            replacements: Vec::new(),
        }
    }
}
