//! Tout ce que l'interface peut demander.

use crate::{
    db,
    settings::{self, Settings},
    state::{AppState, said},
};
use tauri::State;

type Answer<T> = Result<T, String>;

#[tauri::command]
pub fn settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(state: State<AppState>, settings: Settings) -> Answer<()> {
    db::set(&state.db(), settings::KEY, &settings).map_err(said("Réglage non enregistré"))
}
