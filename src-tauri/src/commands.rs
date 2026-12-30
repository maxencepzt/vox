//! Tout ce que l'interface peut demander.

use crate::{
    audio::{self, Microphone},
    db::{self, NetworkEntry},
    dictation::{Dictation, Order},
    files::{self, FileEntry, Format},
    history::{self, Phrase, PhraseQuery, Phrases, Stats},
    media,
    models::{DownloadError, HOST, Installed, Store},
    permissions::{self, Permission, Permissions},
    settings::{self, Settings},
    shortcut,
    state::{AppState, said, state},
    tray,
    updates::{self, Updates},
};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

type Answer<T> = Result<T, String>;

#[tauri::command]
pub fn settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Answer<()> {
    if settings.shortcut != state.settings().shortcut {
        shortcut::replace(&app, &settings.shortcut)?;
    }
    if settings.offline {
        for cancel in state.downloads.lock().unwrap().values() {
            cancel.store(true, Ordering::Relaxed);
        }
    }
    let db = state.db();
    db::set(&db, settings::KEY, &settings).map_err(said("Réglage non enregistré"))?;
    history::forget_old(&db, settings.keep_days).map_err(said("Historique inchangé"))?;
    let _ = app.emit("phrases", ());
    Ok(())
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
            Ok(()) => {
                tray::refresh(&app);
                Ok(true)
            }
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
pub async fn delete_model(app: AppHandle, state: State<'_, AppState>, id: String) -> Answer<()> {
    {
        // Windows refuse d'effacer un fichier encore ouvert. Le verrou, gardé jusqu'au bout,
        // empêche une transcription en cours de recharger le modèle entre-temps.
        let mut engine = state.engine();
        engine.unload(&id);
        state.models.remove(&id).map_err(said("Suppression impossible"))?;
    }
    tray::refresh(&app);
    Ok(())
}

/// Ouvre le sélecteur de fichiers. Répond l'identifiant du modèle, ou rien si l'utilisateur renonce.
#[tauri::command]
pub async fn import_model(app: AppHandle) -> Answer<Option<String>> {
    let Some(file) = app.dialog().file().add_filter("Modèle whisper.cpp", &["bin"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(said("Fichier illisible"))?;
    let id = state(&app).models.import(&path)?;
    tray::refresh(&app);
    Ok(Some(id))
}

/// Démarre une dictée, ou arrête celle en cours.
#[tauri::command]
pub fn toggle_dictation(dictation: State<Dictation>, model: Option<String>) {
    dictation.send(Order::Button { model });
}

/// Répond quand le texte est vraiment dans le presse-papiers.
#[tauri::command(async)]
pub fn copy_text(dictation: State<Dictation>, text: String) -> Answer<()> {
    dictation.copy(text)
}

/// Cache l'affichage de dictée dans `seconds` secondes.
#[tauri::command]
pub fn hide_overlay(dictation: State<Dictation>, seconds: u64) {
    dictation.send(Order::Hide(Duration::from_secs(seconds)));
}

#[tauri::command]
pub async fn microphones() -> Vec<Microphone> {
    audio::microphones()
}

/// Coupe le raccourci le temps d'en enregistrer un nouveau, puis remet celui des réglages.
#[tauri::command]
pub fn pause_shortcut(app: AppHandle, state: State<AppState>, paused: bool) -> Answer<()> {
    if paused {
        shortcut::pause(&app);
        Ok(())
    } else {
        shortcut::replace(&app, &state.settings().shortcut)
    }
}

#[tauri::command(async)]
pub fn permissions() -> Permissions {
    permissions::granted()
}

/// Ouvre la demande de macOS. La réponse se lit ensuite avec `permissions`.
#[tauri::command(async)]
pub fn ask_permission(permission: Permission) {
    permissions::ask(permission);
}

/// Ouvre la fenêtre principale sur un écran donné, depuis l'affichage de dictée.
#[tauri::command]
pub fn open_screen(app: AppHandle, screen: String) {
    tray::show(&app);
    let _ = app.emit("open-screen", screen);
}

/// Numéro de la version qui attend d'être installée.
#[tauri::command]
pub fn update(updates: State<Updates>) -> Option<String> {
    updates.version()
}

/// Relance Vox après l'installation : ne répond qu'en cas d'échec.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Answer<()> {
    updates::install(app).await
}

#[tauri::command]
pub fn phrases(state: State<AppState>, query: PhraseQuery) -> Answer<Phrases> {
    history::phrases(&state.db(), &query).map_err(said("Historique illisible"))
}

#[tauri::command]
pub fn delete_phrase(app: AppHandle, state: State<AppState>, id: i64) -> Answer<()> {
    history::forget(&state.db(), id).map_err(said("Suppression impossible"))?;
    app.emit("phrases", ()).map_err(said("Suppression impossible"))
}

#[tauri::command]
pub fn restore_phrase(app: AppHandle, state: State<AppState>, phrase: Phrase) -> Answer<()> {
    history::restore(&state.db(), &phrase).map_err(said("Phrase perdue"))?;
    app.emit("phrases", ()).map_err(said("Phrase perdue"))
}

#[tauri::command]
pub fn clear_history(app: AppHandle, state: State<AppState>) -> Answer<()> {
    history::forget_all(&state.db()).map_err(said("Historique non effacé"))?;
    app.emit("phrases", ()).map_err(said("Historique non effacé"))
}

#[tauri::command]
pub fn stats(state: State<AppState>) -> Answer<Stats> {
    history::stats(&state.db()).map_err(said("Statistiques illisibles"))
}

#[tauri::command]
pub fn app_icon(state: State<AppState>, app: String) -> Answer<Option<String>> {
    history::app_icon(&state.db(), &app).map_err(said("Icône illisible"))
}

#[tauri::command]
pub fn files(state: State<AppState>) -> Answer<Vec<FileEntry>> {
    files::list(&state.db()).map_err(said("Fichiers illisibles"))
}

/// Ouvre le sélecteur de fichiers, puis lance la transcription.
#[tauri::command]
pub async fn pick_files(app: AppHandle) -> Answer<()> {
    let picked = app.dialog().file().add_filter("Audio ou vidéo", &media::EXTENSIONS).blocking_pick_files();
    let paths = picked.into_iter().flatten().map(|file| file.into_path().map_err(said("Fichier illisible")));
    let paths = paths.collect::<Result<Vec<_>, _>>()?;
    if paths.is_empty() { Ok(()) } else { files::add(&app, paths) }
}

/// Transcrit des fichiers déposés sur la fenêtre.
#[tauri::command]
pub fn transcribe_files(app: AppHandle, paths: Vec<PathBuf>) -> Answer<()> {
    files::add(&app, paths)
}

#[tauri::command]
pub fn delete_file(app: AppHandle, state: State<AppState>, id: i64) -> Answer<()> {
    files::forget(&state.db(), id).map_err(said("Suppression impossible"))?;
    app.emit("files", ()).map_err(said("Suppression impossible"))
}

/// Répond non si l'utilisateur renonce.
#[tauri::command]
pub async fn export_file(app: AppHandle, id: i64, format: Format, timestamps: bool) -> Answer<bool> {
    let file = files::get(&state(&app).db(), id).map_err(said("Fichier introuvable"))?;
    let dialog = app.dialog().file().set_file_name(file.suggested_name(format));
    let Some(target) = dialog.add_filter(format.extension(), &[format.extension()]).blocking_save_file() else {
        return Ok(false);
    };
    let path = target.into_path().map_err(said("Export impossible"))?;
    std::fs::write(path, file.export(format, timestamps)).map_err(said("Export impossible"))?;
    Ok(true)
}
