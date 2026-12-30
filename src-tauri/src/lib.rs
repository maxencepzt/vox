mod commands;
mod db;
mod models;
mod settings;
mod state;

use state::AppState;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            app.manage(AppState::open(&dir)?);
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
        ])
        .run(tauri::generate_context!())
        .expect("impossible de lancer Vox");
}
