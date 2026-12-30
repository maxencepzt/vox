//! Raccourci clavier qui marche dans toutes les apps.

#[cfg(target_os = "macos")]
use crate::modifiers;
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
    pause(app);
    register(app, wanted).map_err(|e| {
        let _ = register(app, &state(app).settings().shortcut);
        said("Ce raccourci est déjà pris ou impossible")(e)
    })
}

fn register(app: &AppHandle, wanted: &str) -> Result<(), tauri_plugin_global_shortcut::Error> {
    #[cfg(target_os = "macos")]
    if let Some(keys) = modifiers::parse(wanted) {
        modifiers::watch(app, keys);
        return Ok(());
    }
    app.global_shortcut().register(wanted)
}

/// Coupe le raccourci pendant que l'utilisateur en enregistre un autre.
pub fn pause(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
    #[cfg(target_os = "macos")]
    modifiers::watch(app, 0);
}
