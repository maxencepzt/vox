//! L'application qui recevra le texte : son nom, son icône, et le collage.

use crate::field::{self, Field};
use arboard::{Clipboard, ImageData};
use base64::{Engine, prelude::BASE64_STANDARD};
use enigo::{
    Direction::{Click, Press, Release},
    Enigo, Key, Keyboard, Settings,
};
use serde::Serialize;
use std::{mem::replace, path::Path, thread::sleep, time::Duration};

/// Le même que dans `tauri.conf.json`.
#[cfg(target_os = "macos")]
const IDENTIFIER: &str = "fr.maxencepzt.vox";

#[derive(Serialize, Clone)]
pub struct ActiveApp {
    pub name: String,
    /// URL `data:` d'une image PNG.
    pub icon: Option<String>,
}

/// L'application au premier plan, sauf si c'est Vox.
pub fn active_app() -> Option<ActiveApp> {
    let window = active_win_pos_rs::get_active_window().ok()?;
    if window.process_id == u64::from(std::process::id()) {
        return None;
    }
    Some(ActiveApp { icon: icon(&window.process_path), name: window.app_name })
}

fn icon(path: &Path) -> Option<String> {
    let icon = file_icon_provider::get_file_icon(path, 64).ok()?;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, icon.width, icon.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.write_header().ok()?.write_image_data(&icon.pixels).ok()?;
    Some(format!("data:image/png;base64,{}", BASE64_STANDARD.encode(bytes)))
}

fn keyboard(ask: bool) -> Result<Enigo, String> {
    Enigo::new(&Settings { open_prompt_to_get_permissions: ask, ..Settings::default() }).map_err(|e| e.to_string())
}

/// macOS demande une autorisation pour écrire dans une autre app. `ask` ouvre sa fenêtre.
pub fn can_paste(ask: bool) -> bool {
    let allowed = keyboard(false).is_ok();
    if allowed || !ask {
        return allowed;
    }
    // L'accord donné à une version précédente ne vaut plus, mais empêche macOS de reposer la question.
    #[cfg(target_os = "macos")]
    if let Err(e) = std::process::Command::new("/usr/bin/tccutil").args(["reset", "Accessibility", IDENTIFIER]).status()
    {
        eprintln!("autorisation : {e}");
    }
    keyboard(true).is_ok()
}

enum Before {
    Text(String),
    Image(ImageData<'static>),
    // shortcut: les autres contenus (fichiers, texte mis en forme) sont perdus après un collage,
    // à sauvegarder par système si ça gêne.
    Other,
}

pub struct Paster {
    // Gardé ouvert : sous Linux, le texte copié disparaît avec celui qui l'a copié.
    clipboard: Clipboard,
    /// macOS n'ouvre sa demande d'autorisation qu'une fois par lancement.
    asked: bool,
}

/// Ce qu'est devenu le texte dicté.
#[derive(Clone, Copy, PartialEq)]
pub enum Outcome {
    Pasted,
    /// Collé, sans savoir si un champ l'a reçu.
    Maybe,
    /// Seulement copié : aucun champ n'attendait de texte.
    NoField,
    /// Seulement copié : macOS n'a pas autorisé Vox.
    Forbidden,
}

impl Paster {
    pub fn new() -> Result<Self, String> {
        Ok(Self { clipboard: Clipboard::new().map_err(|e| e.to_string())?, asked: false })
    }

    pub fn copy(&mut self, text: &str) -> Result<(), String> {
        self.clipboard.set_text(text).map_err(|e| e.to_string())
    }

    /// Colle dans l'app au premier plan, puis remet le contenu précédent du presse-papiers (sauf sous Linux).
    /// S'il n'est pas sûr d'être arrivé, le texte reste dans le presse-papiers.
    pub fn paste(&mut self, text: &str) -> Result<Outcome, String> {
        let Ok(mut keyboard) = keyboard(!replace(&mut self.asked, true)) else {
            return self.copy(text).map(|()| Outcome::Forbidden);
        };
        let field = field::active();
        if field == Field::Missing {
            return self.copy(text).map(|()| Outcome::NoField);
        }
        wait_for_release();
        let before = match self.clipboard.get_text() {
            Ok(text) => Before::Text(text),
            Err(_) => self.clipboard.get_image().map_or(Before::Other, Before::Image),
        };
        self.copy(text)?;
        press_paste(&mut keyboard).map_err(|e| e.to_string())?;
        // L'app lit le presse-papiers après la touche : trop tôt, elle collerait l'ancien contenu.
        sleep(Duration::from_millis(400));
        // Sous Linux, un terminal ignore Ctrl V sans le dire : le texte dicté reste donc dans le presse-papiers.
        if field == Field::Unknown {
            return Ok(Outcome::Maybe);
        }
        if cfg!(target_os = "linux") {
            return Ok(Outcome::Pasted);
        }
        let _ = match before {
            Before::Text(text) => self.clipboard.set_text(text),
            Before::Image(image) => self.clipboard.set_image(image),
            Before::Other => Ok(()),
        };
        Ok(Outcome::Pasted)
    }
}

/// Une touche du raccourci encore tenue changerait ⌘ V en un autre raccourci. Abandonne après une seconde.
fn wait_for_release() {
    #[cfg(target_os = "macos")]
    for _ in 0..50 {
        if crate::modifiers::held() == 0 {
            break;
        }
        sleep(Duration::from_millis(20));
    }
}

fn press_paste(keyboard: &mut Enigo) -> enigo::InputResult<()> {
    // Touche physique du V : passer par la lettre obligerait à travailler sur le fil principal.
    // shortcut: ne convient pas à un clavier Dvorak, à traduire selon la disposition si besoin.
    #[cfg(target_os = "macos")]
    let (command, v) = (Key::Meta, Key::Other(9));
    #[cfg(target_os = "windows")]
    let (command, v) = (Key::Control, Key::Other(0x56));
    #[cfg(target_os = "linux")]
    let (command, v) = (Key::Control, Key::Unicode('v'));

    // Une touche du raccourci encore enfoncée changerait Ctrl V en Ctrl Maj V.
    #[cfg(not(target_os = "macos"))]
    for held in [Key::Shift, Key::Alt, Key::Meta] {
        keyboard.key(held, Release)?;
    }
    keyboard.key(command, Press)?;
    let pressed = keyboard.key(v, Click);
    keyboard.key(command, Release)?;
    pressed
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn only_the_permission_of_vox_is_reset() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], super::IDENTIFIER);
    }
}
