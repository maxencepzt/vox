//! Les deux accès dont Vox a besoin : le micro, et le droit d'écrire dans les autres apps.
//! Seul macOS les demande, ailleurs ils sont déjà donnés.

use crate::target::keyboard;
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub struct Permissions {
    microphone: bool,
    paste: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    Microphone,
    Paste,
}

pub fn granted() -> Permissions {
    Permissions { microphone: hears(), paste: keyboard(false).is_ok() }
}

#[cfg(not(target_os = "macos"))]
fn hears() -> bool {
    true
}

#[cfg(not(target_os = "macos"))]
pub fn ask(_: Permission) {}

#[cfg(target_os = "macos")]
use macos::hears;

#[cfg(target_os = "macos")]
pub use macos::ask;

#[cfg(target_os = "macos")]
mod macos {
    use super::{Permission, keyboard};
    use block2::RcBlock;
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
    use std::process::Command;

    /// Le même que dans `tauri.conf.json`.
    const IDENTIFIER: &str = "fr.maxencepzt.vox";

    fn microphone() -> AVAuthorizationStatus {
        // SAFETY: constante d'AVFoundation, et simple lecture permise depuis n'importe quel fil.
        unsafe {
            AVMediaTypeAudio
                .map_or(AVAuthorizationStatus::Denied, |audio| AVCaptureDevice::authorizationStatusForMediaType(audio))
        }
    }

    pub fn hears() -> bool {
        microphone() == AVAuthorizationStatus::Authorized
    }

    /// Ouvre la demande de macOS, sans attendre la réponse.
    pub fn ask(permission: Permission) {
        match permission {
            Permission::Microphone if microphone() == AVAuthorizationStatus::NotDetermined => {
                // SAFETY: le bloc ne capture rien, et macOS en garde sa propre copie.
                unsafe {
                    if let Some(audio) = AVMediaTypeAudio {
                        AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &RcBlock::new(|_| {}));
                    }
                }
            }
            // Après un refus, macOS ne repose plus la question : il faut changer le réglage.
            Permission::Microphone => open_settings("Privacy_Microphone"),
            Permission::Paste => {
                if keyboard(false).is_err() {
                    // L'accord donné à une version précédente ne vaut plus, mais empêche macOS de reposer la question.
                    run("/usr/bin/tccutil", &["reset", "Accessibility", IDENTIFIER]);
                    let _ = keyboard(true);
                }
                // La bonne page a changé de nom avec macOS 27.3 : on l'ouvre nous-mêmes. Utile aussi pour ajouter une app.
                open_settings("Privacy_Accessibility");
            }
        }
    }

    fn open_settings(page: &str) {
        run(
            "/usr/bin/open",
            &[&format!("x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?{page}")],
        );
    }

    fn run(program: &str, args: &[&str]) {
        if let Err(e) = Command::new(program).args(args).status() {
            eprintln!("autorisation : {e}");
        }
    }

    #[test]
    fn only_the_permission_of_vox_is_reset() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["identifier"], IDENTIFIER);
    }
}
