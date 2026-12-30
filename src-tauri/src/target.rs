//! L'application qui recevra le texte : son nom, son icône, et le collage.

use arboard::{Clipboard, ImageData};
use base64::{Engine, prelude::BASE64_STANDARD};
use enigo::{
    Direction::{Click, Press, Release},
    Enigo, Key, Keyboard, Settings,
};
use serde::Serialize;
use std::{
    mem::replace,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};
use tauri::AppHandle;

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

/// `ask` ouvre la demande de macOS si l'autorisation manque.
pub fn keyboard(ask: bool) -> Result<Enigo, String> {
    Enigo::new(&Settings { open_prompt_to_get_permissions: ask, ..Settings::default() }).map_err(|e| e.to_string())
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

    /// Colle tout de suite dans l'app au premier plan, puis remet le contenu précédent du presse-papiers.
    /// Si l'app n'en a pas voulu, le texte reste dans le presse-papiers. `pasted` est appelé dès qu'elle l'a pris.
    pub fn paste(&mut self, app: &AppHandle, text: &str, pasted: impl FnOnce()) -> Result<Outcome, String> {
        let Ok(mut keyboard) = keyboard(!replace(&mut self.asked, true)) else {
            return self.copy(text).map(|()| Outcome::Forbidden);
        };
        wait_for_release();
        let before = match self.clipboard.get_text() {
            Ok(text) => Before::Text(text),
            Err(_) => self.clipboard.get_image().map_or(Before::Other, Before::Image),
        };
        let taken = self.offer(app, text)?;
        press_paste(&mut keyboard).map_err(|e| e.to_string())?;
        let start = Instant::now();
        if !taken() {
            // Fournit le texte pour de bon : la promesse disparaîtrait avec Vox.
            self.copy(text)?;
            return Ok(if forbidden() { Outcome::Forbidden } else { Outcome::NoField });
        }
        pasted();
        // Sous Linux, un terminal ignore Ctrl V sans le dire : le texte dicté reste dans le presse-papiers.
        if cfg!(target_os = "linux") {
            return Ok(Outcome::Pasted);
        }
        // Une app peut relire le presse-papiers : trop tôt, elle collerait l'ancien contenu.
        sleep(RESTORE.saturating_sub(start.elapsed()));
        let _ = match before {
            Before::Text(text) => self.clipboard.set_text(text),
            Before::Image(image) => self.clipboard.set_image(image),
            Before::Other => Ok(()),
        };
        Ok(Outcome::Pasted)
    }

    /// Met le texte à disposition. La fonction rendue attend de savoir si une app l'a pris.
    #[cfg(target_os = "macos")]
    fn offer(&mut self, app: &AppHandle, text: &str) -> Result<impl FnOnce() -> bool + use<>, String> {
        use std::sync::mpsc::channel;
        let ((read, taken), (ready, offered)) = (channel(), channel());
        let text = text.to_owned();
        app.run_on_main_thread(move || {
            let board = objc2_app_kit::NSPasteboard::generalPasteboard();
            let _ = ready.send(crate::promise::offer(&board, text, read));
        })
        .map_err(|e| e.to_string())?;
        if offered.recv_timeout(TAKEN) != Ok(true) {
            return Err("presse-papiers indisponible".into());
        }
        Ok(move || taken.recv_timeout(TAKEN).is_ok())
    }

    // shortcut: seul macOS dit si une app a pris le texte, ailleurs on suppose que oui.
    // À compléter avec le rendu différé du presse-papiers sous Windows.
    #[cfg(not(target_os = "macos"))]
    fn offer(&mut self, _: &AppHandle, text: &str) -> Result<impl FnOnce() -> bool + use<>, String> {
        self.copy(text)?;
        Ok(|| true)
    }
}

/// Temps laissé à une app pour prendre le texte.
#[cfg(target_os = "macos")]
const TAKEN: Duration = Duration::from_millis(1000);
/// Délai avant de remettre l'ancien contenu du presse-papiers.
const RESTORE: Duration = Duration::from_millis(400);

/// Depuis macOS 27.3, l'accès peut être limité à certaines apps. Celle au premier plan est-elle exclue ?
#[cfg(target_os = "macos")]
fn forbidden() -> bool {
    use objc2_application_services::{AXError, AXUIElement};
    use objc2_core_foundation::{CFString, CFType};
    use std::ptr::{NonNull, null};

    let Some(pid) = active_win_pos_rs::get_active_window().ok().and_then(|w| i32::try_from(w.process_id).ok()) else {
        return false;
    };
    let mut role: *const CFType = null();
    // SAFETY: `role` reste valide pendant l'appel. En cas de succès, l'objet rendu nous appartient.
    unsafe {
        let app = AXUIElement::new_application(pid);
        app.set_messaging_timeout(0.5);
        let error = app.copy_attribute_value(&CFString::from_static_str("AXRole"), NonNull::from(&mut role));
        if let Some(role) = NonNull::new(role.cast_mut()) {
            drop(objc2_core_foundation::CFRetained::from_raw(role));
        }
        error == AXError::APIDisabled
    }
}

#[cfg(not(target_os = "macos"))]
fn forbidden() -> bool {
    false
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
