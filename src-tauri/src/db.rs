//! Base SQLite locale : réglages, journal réseau et historique.

use crate::history;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;

const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE connections (id INTEGER PRIMARY KEY, at TEXT NOT NULL, host TEXT NOT NULL, what TEXT NOT NULL);
",
    "
    CREATE TABLE apps (name TEXT PRIMARY KEY, icon TEXT);
    CREATE TABLE dictations (
        id INTEGER PRIMARY KEY, at TEXT NOT NULL, app TEXT, words INTEGER NOT NULL, seconds REAL NOT NULL
    );
    CREATE TABLE phrases (
        id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, app TEXT, text TEXT NOT NULL, raw TEXT,
        removed INTEGER NOT NULL, words INTEGER NOT NULL, seconds REAL NOT NULL, model TEXT NOT NULL
    );
    CREATE INDEX phrases_at ON phrases (at);
",
    "
    CREATE TABLE fillers (
        day TEXT NOT NULL, word TEXT NOT NULL, count INTEGER NOT NULL, PRIMARY KEY (day, word)
    );
",
    "
    CREATE TABLE files (
        id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, at TEXT NOT NULL, seconds REAL NOT NULL,
        model TEXT NOT NULL, status TEXT NOT NULL, error TEXT, segments TEXT NOT NULL
    );
",
];

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let mut db = Connection::open(path)?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    // Une phrase effacée doit l'être aussi dans le fichier.
    db.pragma_update_and_check(None, "secure_delete", true, |_| Ok(()))?;
    history::prepare(&db)?;
    let done: u32 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(done as usize) {
        let tx = db.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as u32 + 1)?;
        tx.commit()?;
    }
    Ok(db)
}

/// À appeler après avoir effacé du texte : le journal de SQLite en garde sinon une copie.
pub fn wipe_journal(db: &Connection) -> rusqlite::Result<()> {
    db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
}

pub fn get<T: DeserializeOwned + Default>(db: &Connection, key: &str) -> rusqlite::Result<T> {
    let json: Option<String> =
        db.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    // Une valeur illisible (réglage d'une autre version) revient au réglage par défaut.
    Ok(json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
}

pub fn set<T: Serialize>(db: &Connection, key: &str, value: &T) -> rusqlite::Result<()> {
    let json = serde_json::to_string(value).expect("un réglage est toujours sérialisable");
    db.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        params![key, json],
    )?;
    Ok(())
}

/// Dans le journal réseau, à la place d'un nom de modèle.
const UPDATE: &str = "update";

#[derive(Serialize)]
pub struct NetworkEntry {
    at: String,
    host: String,
    what: String,
}

pub fn log_connection(db: &Connection, host: &str, what: &str) -> rusqlite::Result<()> {
    let at = chrono::Local::now().format("%FT%T").to_string();
    db.execute("INSERT INTO connections (at, host, what) VALUES (?1, ?2, ?3)", params![at, host, what])?;
    Ok(())
}

/// Une seule ligne pour toutes les recherches de mise à jour : elles rempliraient le journal.
pub fn log_update(db: &Connection, host: &str) -> rusqlite::Result<()> {
    db.execute("DELETE FROM connections WHERE what = ?1", [UPDATE])?;
    log_connection(db, host, UPDATE)
}

pub fn connections(db: &Connection) -> rusqlite::Result<Vec<NetworkEntry>> {
    db.prepare("SELECT at, host, what FROM connections ORDER BY id DESC")?
        .query_map([], |r| Ok(NetworkEntry { at: r.get(0)?, host: r.get(1)?, what: r.get(2)? }))?
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reopening_keeps_the_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vox.db");
        set(&open(&path).unwrap(), "model", &"parakeet").unwrap();
        assert_eq!(get::<String>(&open(&path).unwrap(), "model").unwrap(), "parakeet");
    }

    #[test]
    fn update_checks_share_one_line_of_the_journal() {
        let dir = tempfile::tempdir().unwrap();
        let db = open(&dir.path().join("vox.db")).unwrap();
        log_connection(&db, "huggingface.co", "parakeet").unwrap();
        log_update(&db, "github.com").unwrap();
        log_update(&db, "github.com").unwrap();
        let whats: Vec<_> = connections(&db).unwrap().into_iter().map(|c| c.what).collect();
        assert_eq!(whats, [UPDATE, "parakeet"]);
    }

    #[test]
    fn an_unreadable_setting_falls_back_to_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let db = open(&dir.path().join("vox.db")).unwrap();
        set(&db, "speed", &"rapide").unwrap();
        assert_eq!(get::<u32>(&db, "speed").unwrap(), 0);
    }
}
