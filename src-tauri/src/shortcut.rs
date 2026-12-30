//! Raccourci clavier qui marche dans toutes les apps.

use crate::{
    dictation::{Dictation, Order},
    state::{said, state},
};
use tauri::{AppHandle, Manager, Wry, plugin::TauriPlugin};
use tauri_plugin_global_shortcut::{Builder, GlobalShortcutExt, ShortcutState};

pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new()
        .with_handler(|app, _, event| {
            app.state::<Dictation>().send(match event.state {
                ShortcutState::Pressed => Order::ShortcutPressed,
                ShortcutState::Released => Order::ShortcutReleased,
            });
        })
        .build()
}

/// Remplace le raccourci actif. Si le nouveau est refusé, l'ancien est remis.
pub fn replace(app: &AppHandle, wanted: &str) -> Result<(), String> {
    let manager = app.global_shortcut();
    let _ = manager.unregister_all();
    manager.register(wanted).map_err(|e| {
        let _ = manager.register(state(app).settings().shortcut.as_str());
        said("Ce raccourci est déjà pris ou impossible")(e)
    })
}

/// Coupe le raccourci pendant que l'utilisateur en enregistre un autre.
pub fn pause(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
}
