use crate::{
    db,
    settings::{self, Settings},
};
use rusqlite::Connection;
use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
};

pub struct AppState {
    db: Mutex<Connection>,
}

impl AppState {
    pub fn open(dir: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        std::fs::create_dir_all(dir)?;
        Ok(Self { db: Mutex::new(db::open(&dir.join("vox.db"))?) })
    }

    pub fn db(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn settings(&self) -> Settings {
        db::get(&self.db(), settings::KEY).unwrap_or_default()
    }
}

/// Traduit une erreur technique en message pour l'interface.
pub fn said<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> String + '_ {
    move |e| format!("{what} : {e}")
}
