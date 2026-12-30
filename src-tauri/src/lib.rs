mod commands;
mod db;
mod settings;
mod state;

use state::AppState;
use tauri::Manager;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            app.manage(AppState::open(&dir)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![commands::settings, commands::save_settings])
        .run(tauri::generate_context!())
        .expect("impossible de lancer Vox");
}
