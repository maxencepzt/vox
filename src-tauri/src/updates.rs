//! Mises à jour de Vox : cherchées sur GitHub, proposées dans l'app, installées quand l'utilisateur le demande.
//! Seul un fichier signé avec la clé privée de Vox est accepté (`pubkey`, dans `tauri.conf.json`).

use crate::{
    db,
    dictation::{Dictation, Order},
    files,
    state::{said, state},
    tray,
};
use std::{
    sync::{Mutex, mpsc::channel},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

const HOST: &str = "github.com";
const EVERY: Duration = Duration::from_secs(6 * 3600);
/// Après un échec : au démarrage de l'ordinateur, le réseau arrive souvent après Vox.
const RETRY: Duration = Duration::from_secs(15 * 60);

/// La mise à jour trouvée, pas encore installée.
#[derive(Default)]
pub struct Updates(Mutex<Option<Update>>);

impl Updates {
    fn found(&self) -> Option<Update> {
        self.0.lock().unwrap().clone()
    }

    pub fn version(&self) -> Option<String> {
        self.found().map(|update| update.version)
    }
}

pub fn start(app: &AppHandle) {
    // En développement, une mise à jour remplacerait le programme en cours d'écriture.
    if tauri::is_dev() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let result = tauri::async_runtime::block_on(look(&app));
            std::thread::sleep(if result.is_ok() { EVERY } else { RETRY });
        }
    });
}

/// Un échec reste muet : l'utilisateur n'a rien demandé.
async fn look(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    if state(app).settings().offline {
        return Ok(());
    }
    db::log_update(&state(app).db(), HOST)?;
    let update = app.updater_builder().timeout(Duration::from_secs(30)).build()?.check().await?;
    let version = update.as_ref().map(|update| update.version.clone());
    *app.state::<Updates>().0.lock().unwrap() = update;
    app.emit("update", version)?;
    tray::refresh(app);
    Ok(())
}

/// Télécharge la mise à jour, l'installe et relance Vox. Ne répond donc qu'en cas d'échec.
pub async fn install(app: AppHandle) -> Result<(), String> {
    let Some(mut update) = app.state::<Updates>().found() else { return Err("Vox est déjà à jour".into()) };
    if state(&app).settings().offline {
        return Err("Le mode hors ligne bloque les mises à jour".into());
    }
    if files::busy(&state(&app).db()).map_err(said("Mise à jour impossible"))? {
        return Err("Attends la fin de la transcription du fichier, puis réessaie".into());
    }
    let _ = db::log_update(&state(&app).db(), HOST);
    // Le délai de la recherche couperait un téléchargement lent.
    update.timeout = None;
    let (mut received, mut last) = (0, u64::MAX);
    let progress = |chunk: usize, total: Option<u64>| {
        received += chunk as u64;
        let percent = received * 100 / total.unwrap_or(received).max(1);
        if percent != last {
            last = percent;
            let _ = app.emit("update-progress", percent);
        }
    };
    let bytes = update.download(progress, || {}).await.map_err(said("Mise à jour interrompue"))?;

    let (sender, failure) = channel();
    let handle = app.clone();
    // Redémarrer au milieu d'une dictée perdrait le texte.
    app.state::<Dictation>().send(Order::WhenIdle(Box::new(move || match update.install(bytes) {
        Ok(()) => handle.restart(),
        Err(e) => drop(sender.send(e)),
    })));
    let failure = tauri::async_runtime::spawn_blocking(move || failure.recv()).await;
    Err(match failure {
        Ok(Ok(e)) => said("Mise à jour non installée")(e),
        _ => "Mise à jour non installée".into(),
    })
}
