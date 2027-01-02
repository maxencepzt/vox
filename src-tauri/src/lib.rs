mod audio;
mod cleanup;
mod commands;
mod cursor;
mod db;
mod dictation;
mod dictionary;
mod engine;
mod files;
mod history;
mod live;
mod media;
mod models;
#[cfg(target_os = "macos")]
mod modifiers;
mod overlay;
mod permissions;
#[cfg(target_os = "macos")]
mod promise;
mod settings;
mod shortcut;
mod state;
mod target;
mod text;
mod tray;
mod updates;

use state::{AppState, state};
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_dialog::DialogExt;
use updates::Updates;

pub fn run() {
    let builder = tauri::Builder::default();
    // Relancer Vox montre la fenêtre déjà ouverte. macOS le fait tout seul.
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show(app)));
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(shortcut::plugin())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            app.manage(AppState::open(&dir)?);
            app.manage(Updates::default());
            let keep = state(app).settings().keep_days;
            history::forget_old(&state(app).db(), keep)?;
            overlay::create(app.handle())?;
            dictation::start(app.handle());
            files::start(app.handle())?;
            tray::create(app.handle())?;
            updates::start(app.handle());
            let wanted = state(app).settings().shortcut;
            if let Err(e) = shortcut::replace(app.handle(), &wanted) {
                let message = format!("{e}\n\nChoisis-en un autre dans Réglages.");
                app.dialog().message(message).title("Vox").show(|_| {});
            }
            Ok(())
        })
        // Fermer la fenêtre laisse Vox écouter le raccourci. On quitte depuis le menu de l'icône.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings,
            commands::save_settings,
            commands::connections,
            commands::models,
            commands::download_model,
            commands::cancel_download,
            commands::delete_model,
            commands::import_model,
            commands::toggle_dictation,
            commands::phrases,
            commands::delete_phrase,
            commands::restore_phrase,
            commands::clear_history,
            commands::stats,
            commands::app_icon,
            commands::files,
            commands::pick_files,
            commands::transcribe_files,
            commands::delete_file,
            commands::export_file,
            commands::copy_text,
            commands::hide_overlay,
            commands::microphones,
            commands::pause_shortcut,
            commands::permissions,
            commands::ask_permission,
            commands::open_screen,
            commands::update,
            commands::install_update,
        ])
        .build(tauri::generate_context!())
        .expect("impossible de lancer Vox")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let RunEvent::Reopen { .. } = event {
                tray::show(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _: (_, RunEvent) = (app, event);
        });
}
