use crate::{
    db,
    engine::Engine,
    models::Store,
    settings::{self, Settings},
};
use rusqlite::Connection;
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, MutexGuard, TryLockError, atomic::AtomicBool},
};
use tauri::Manager;

pub struct AppState {
    db: Mutex<Connection>,
    pub models: Store,
    engine: Mutex<Engine>,
    /// Drapeau d'annulation de chaque téléchargement en cours.
    pub downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl AppState {
    pub fn open(dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(dir)?;
        Ok(Self {
            db: Mutex::new(db::open(&dir.join("vox.db"))?),
            models: Store::new(dir.join("models"))?,
            engine: Mutex::default(),
            downloads: Mutex::default(),
        })
    }

    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Le moteur, avec ce modèle chargé. Le verrou garantit qu'il le reste jusqu'à la fin de la transcription.
    pub fn engine_with(&self, model: &str) -> Result<MutexGuard<'_, Engine>, String> {
        let mut engine = self.engine();
        let (kind, path) = self.models.locate(model).ok_or("Modèle introuvable")?;
        engine.load(model, kind, &path).map_err(|e| e.to_string())?;
        Ok(engine)
    }

    /// Le moteur, seulement s'il est libre et que ce modèle y est déjà : n'attend pas et ne charge rien.
    pub fn engine_if_free(&self, model: &str) -> Option<MutexGuard<'_, Engine>> {
        let engine = match self.engine.try_lock() {
            Ok(engine) => engine,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        engine.has(model).then_some(engine)
    }

    pub fn engine(&self) -> MutexGuard<'_, Engine> {
        self.engine.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn settings(&self) -> Settings {
        db::get(&self.db(), settings::KEY).unwrap_or_default()
    }
}

/// Raccourci pour lire l'état depuis n'importe quel fil.
pub fn state<R: tauri::Runtime, M: Manager<R>>(app: &M) -> tauri::State<'_, AppState> {
    app.state()
}

/// Traduit une erreur technique en message pour l'interface.
pub fn said<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ {
    move |e| format!("{what} : {e}")
}
