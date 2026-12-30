//! Tout ce que l'interface peut demander.

use crate::{
    db::{self, NetworkEntry},
    models::{DownloadError, HOST, Installed, Store},
    settings::{self, Settings},
    state::{AppState, said, state},
};
use serde::Serialize;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

type Answer<T> = Result<T, String>;

#[tauri::command]
pub fn settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(state: State<AppState>, settings: Settings) -> Answer<()> {
    if settings.offline {
        for cancel in state.downloads.lock().unwrap().values() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
    db::set(&state.db(), settings::KEY, &settings).map_err(said("Réglage non enregistré"))
}

#[tauri::command]
pub fn connections(state: State<AppState>) -> Answer<Vec<NetworkEntry>> {
    db::connections(&state.db()).map_err(said("Journal illisible"))
}

#[tauri::command]
pub fn models(state: State<AppState>) -> Vec<Installed> {
    state.models.list()
}

#[derive(Serialize, Clone)]
struct Progress<'a> {
    id: &'a str,
    /// De 0 à 100.
    percent: u64,
}

/// Répond `true` quand le modèle est installé, `false` si l'utilisateur a annulé.
#[tauri::command]
pub async fn download_model(app: AppHandle, id: String) -> Answer<bool> {
    let entry = Store::entry(&id).ok_or("Modèle inconnu")?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let state = state(&app);
        if state.settings().offline {
            return Err("Le mode hors ligne bloque les téléchargements".into());
        }
        let mut downloads = state.downloads.lock().unwrap();
        if downloads.contains_key(&id) {
            return Err("Ce modèle est déjà en cours de téléchargement".into());
        }
        downloads.insert(id.clone(), cancel.clone());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = state(&app);
        let _ = db::log_connection(&state.db(), HOST, &id);
        let mut last = u64::MAX;
        let result = state.models.download(entry, &cancel, |received| {
            let percent = received * 100 / entry.size();
            if percent != last {
                last = percent;
                let _ = app.emit("download", Progress { id: &id, percent });
            }
        });
        state.downloads.lock().unwrap().remove(&id);
        match result {
            Ok(()) => Ok(true),
            Err(DownloadError::Cancelled) => {
                state.models.discard_partial(entry);
                Ok(false)
            }
            Err(DownloadError::Failed(e)) => Err(format!("Téléchargement interrompu : {e}")),
        }
    })
    .await
    .map_err(said("Téléchargement interrompu"))?
}

#[tauri::command]
pub fn cancel_download(state: State<AppState>, id: String) {
    if let Some(cancel) = state.downloads.lock().unwrap().get(&id) {
        cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
pub async fn delete_model(state: State<'_, AppState>, id: String) -> Answer<()> {
    state.models.remove(&id).map_err(said("Suppression impossible"))
}

/// Ouvre le sélecteur de fichiers. Répond l'identifiant du modèle, ou rien si l'utilisateur renonce.
#[tauri::command]
pub async fn import_model(app: AppHandle) -> Answer<Option<String>> {
    let Some(file) = app.dialog().file().add_filter("Modèle whisper.cpp", &["bin"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(said("Fichier illisible"))?;
    state(&app).models.import(&path).map(Some)
}
