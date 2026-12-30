mod audio;
mod commands;
mod db;
mod dictation;
mod dictionary;
mod engine;
mod files;
mod history;
mod media;
mod models;
mod overlay;
mod settings;
mod shortcut;
mod state;
mod target;
mod text;
mod tray;

use state::{AppState, state};
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(shortcut::plugin())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            app.manage(AppState::open(&dir)?);
            let keep = state(app).settings().keep_days;
            history::forget_old(&state(app).db(), keep)?;
            overlay::create(app.handle())?;
            dictation::start(app.handle());
            files::start(app.handle())?;
            tray::create(app.handle())?;
            let wanted = state(app).settings().shortcut;
            if let Err(e) = shortcut::replace(app.handle(), &wanted) {
                eprintln!("{e}");
            }
            Ok(())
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
            commands::microphones,
            commands::pause_shortcut,
            commands::can_paste,
            commands::open_screen,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de lancer Vox");
}
