//! Ce que Vox garde d'une dictée : ses chiffres, et sa phrase si l'utilisateur le veut bien.

use crate::{db, target::ActiveApp, text};
use rusqlite::{Connection, OptionalExtension, Row, functions::FunctionFlags, params};
use serde::{Deserialize, Serialize};

/// Pour les statistiques. Ne contient aucun texte et reste quand l'historique est effacé.
#[derive(Serialize)]
pub struct DictationStat {
    at: String,
    app: Option<String>,
    words: u32,
    seconds: f32,
}

#[derive(Serialize)]
pub struct FillerCount {
    day: String,
    word: String,
    count: u32,
}

#[derive(Serialize)]
pub struct Stats {
    dictations: Vec<DictationStat>,
    fillers: Vec<FillerCount>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct Phrase {
    pub id: i64,
    pub at: String,
    pub app: Option<String>,
    pub text: String,
    /// Le texte avant nettoyage, si des répétitions ont été retirées.
    pub raw: Option<String>,
    pub removed: u32,
    pub words: u32,
    pub seconds: f32,
    pub model: String,
}

#[derive(Deserialize, Default)]
pub struct PhraseQuery {
    pub search: String,
    pub app: Option<String>,
    pub exclude: Vec<String>,
    pub limit: u32,
    pub offset: u32,
}

#[derive(Serialize)]
pub struct Phrases {
    pub phrases: Vec<Phrase>,
    total: u32,
}

fn now() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

/// Sans majuscules ni accents, pour retrouver « Été » en cherchant « ete ».
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            '’' => '\'',
            // « midi ? » s'écrit avec une espace insécable, que personne ne tape dans la recherche.
            text::NO_BREAK => ' ',
            other => other,
        })
        .collect()
}

pub fn prepare(db: &Connection) -> rusqlite::Result<()> {
    db.create_scalar_function("fold", 1, FunctionFlags::SQLITE_DETERMINISTIC, |c| Ok(fold(&c.get::<String>(0)?)))
}

/// Enregistre une dictée. `id` et `at` de `phrase` sont ignorés, ils sont fixés ici.
pub fn record(
    db: &mut Connection,
    app: Option<&ActiveApp>,
    phrase: &Phrase,
    keep: Option<u32>,
) -> rusqlite::Result<()> {
    let at = now().format("%FT%T").to_string();
    let tx = db.transaction()?;
    if let Some(app) = app {
        tx.execute(
            "INSERT INTO apps (name, icon) VALUES (?1, ?2)
             ON CONFLICT (name) DO UPDATE SET icon = coalesce(excluded.icon, icon)",
            params![app.name, app.icon],
        )?;
    }
    tx.execute(
        "INSERT INTO dictations (at, app, words, seconds) VALUES (?1, ?2, ?3, ?4)",
        params![at, phrase.app, phrase.words, phrase.seconds],
    )?;
    // Le modèle de relecture retire les « du coup » : on compte ce qui a été dit. Une boucle, elle, compterait trop.
    let spoken = phrase.raw.as_ref().filter(|_| phrase.removed == 0).unwrap_or(&phrase.text);
    for (word, count) in text::fillers(spoken) {
        tx.execute(
            "INSERT INTO fillers (day, word, count) VALUES (?1, ?2, ?3)
             ON CONFLICT (day, word) DO UPDATE SET count = count + excluded.count",
            params![&at[..10], word, count],
        )?;
    }
    if keep != Some(0) {
        insert(&tx, None, &Phrase { at, ..phrase.clone() })?;
    }
    tx.commit()?;
    forget_old(db, keep)
}

fn insert(db: &Connection, id: Option<i64>, p: &Phrase) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR IGNORE INTO phrases (id, at, app, text, raw, removed, words, seconds, model)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![id, p.at, p.app, p.text, p.raw, p.removed, p.words, p.seconds, p.model],
    )?;
    Ok(())
}

/// Supprime les phrases plus vieilles que `keep` jours. Rien : tout garder.
pub fn forget_old(db: &Connection, keep: Option<u32>) -> rusqlite::Result<()> {
    let Some(days) = keep else { return Ok(()) };
    let limit = now() - chrono::Duration::days(days.into());
    if db.execute("DELETE FROM phrases WHERE at < ?1", [limit.format("%FT%T").to_string()])? > 0 {
        db::wipe_journal(db)?;
    }
    Ok(())
}

pub fn forget(db: &Connection, id: i64) -> rusqlite::Result<()> {
    if db.execute("DELETE FROM phrases WHERE id = ?1", [id])? > 0 {
        db::wipe_journal(db)?;
    }
    Ok(())
}

pub fn restore(db: &Connection, phrase: &Phrase) -> rusqlite::Result<()> {
    insert(db, Some(phrase.id), phrase)
}

pub fn forget_all(db: &Connection) -> rusqlite::Result<()> {
    db.execute("DELETE FROM phrases", [])?;
    db::wipe_journal(db)
}

pub fn phrases(db: &Connection, query: &PhraseQuery) -> rusqlite::Result<Phrases> {
    const FILTER: &str = "FROM phrases
        WHERE instr(fold(text), fold(?1)) > 0
          AND (?2 IS NULL OR app = ?2)
          AND (app IS NULL OR app NOT IN (SELECT value FROM json_each(?3)))";
    let exclude = serde_json::to_string(&query.exclude).expect("une liste de textes est sérialisable");
    let total =
        db.query_row(&format!("SELECT count(*) {FILTER}"), params![query.search, query.app, exclude], |r| r.get(0))?;
    let read = |r: &Row| {
        Ok(Phrase {
            id: r.get(0)?,
            at: r.get(1)?,
            app: r.get(2)?,
            text: r.get(3)?,
            raw: r.get(4)?,
            removed: r.get(5)?,
            words: r.get(6)?,
            seconds: r.get(7)?,
            model: r.get(8)?,
        })
    };
    let phrases = db
        .prepare(&format!(
            "SELECT id, at, app, text, raw, removed, words, seconds, model {FILTER}
             ORDER BY at DESC, id DESC LIMIT ?4 OFFSET ?5"
        ))?
        .query_map(params![query.search, query.app, exclude, query.limit, query.offset], read)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Phrases { phrases, total })
}

pub fn stats(db: &Connection) -> rusqlite::Result<Stats> {
    let dictations = db
        .prepare("SELECT at, app, words, seconds FROM dictations ORDER BY at, id")?
        .query_map([], |r| Ok(DictationStat { at: r.get(0)?, app: r.get(1)?, words: r.get(2)?, seconds: r.get(3)? }))?
        .collect::<rusqlite::Result<_>>()?;
    let fillers = db
        .prepare("SELECT day, word, count FROM fillers")?
        .query_map([], |r| Ok(FillerCount { day: r.get(0)?, word: r.get(1)?, count: r.get(2)? }))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Stats { dictations, fillers })
}

pub fn app_icon(db: &Connection, app: &str) -> rusqlite::Result<Option<String>> {
    Ok(db.query_row("SELECT icon FROM apps WHERE name = ?1", [app], |r| r.get(0)).optional()?.flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let db = crate::db::open(&dir.path().join("vox.db")).unwrap();
        (dir, db)
    }

    fn phrase(app: Option<&str>, text: &str) -> Phrase {
        Phrase {
            id: 0,
            at: String::new(),
            app: app.map(Into::into),
            text: text.into(),
            raw: None,
            removed: 0,
            words: 3,
            seconds: 1.5,
            model: "parakeet-v3".into(),
        }
    }

    fn texts(db: &Connection, query: PhraseQuery) -> Vec<String> {
        let query = PhraseQuery { limit: 50, ..query };
        phrases(db, &query).unwrap().phrases.into_iter().map(|p| p.text).collect()
    }

    #[test]
    fn search_ignores_case_and_accents_and_filters_by_app() {
        let (_dir, mut db) = db();
        for p in
            [phrase(Some("Mail"), "L'été arrive"), phrase(Some("Notion"), "Il fait 100 % beau"), phrase(None, "Été")]
        {
            record(&mut db, None, &p, None).unwrap();
        }
        assert_eq!(texts(&db, PhraseQuery { search: "ETE".into(), ..Default::default() }), ["Été", "L'été arrive"]);
        let question = phrase(None, &format!("Tu viens{}?", text::NO_BREAK));
        record(&mut db, None, &question, None).unwrap();
        assert_eq!(texts(&db, PhraseQuery { search: "viens ?".into(), ..Default::default() }).len(), 1);
        forget(&db, 4).unwrap();
        assert_eq!(texts(&db, PhraseQuery { search: "%".into(), ..Default::default() }), ["Il fait 100 % beau"]);
        assert_eq!(texts(&db, PhraseQuery { app: Some("Mail".into()), ..Default::default() }), ["L'été arrive"]);
        let others = PhraseQuery { exclude: vec!["Mail".into(), "Notion".into()], ..Default::default() };
        assert_eq!(texts(&db, others), ["Été"]);
    }

    #[test]
    fn a_deleted_phrase_can_come_back_once() {
        let (_dir, mut db) = db();
        record(&mut db, None, &phrase(None, "Oups"), None).unwrap();
        let saved = phrases(&db, &PhraseQuery { limit: 1, ..Default::default() }).unwrap().phrases.remove(0);
        forget(&db, saved.id).unwrap();
        assert!(texts(&db, PhraseQuery::default()).is_empty());
        restore(&db, &saved).unwrap();
        restore(&db, &saved).unwrap();
        assert_eq!(texts(&db, PhraseQuery::default()), ["Oups"]);
    }

    fn on_disk(dir: &tempfile::TempDir, secret: &str) -> bool {
        std::fs::read_dir(dir.path()).unwrap().any(|file| {
            let bytes = std::fs::read(file.unwrap().path()).unwrap();
            bytes.windows(secret.len()).any(|w| w == secret.as_bytes())
        })
    }

    #[test]
    fn a_forgotten_phrase_leaves_no_text_on_disk() {
        let (dir, db) = db();
        let old = Phrase { id: 1, at: "2020-01-01T10:00:00".into(), ..phrase(None, "phrase secrete") };
        for erase in [|db: &Connection| forget(db, 1), |db: &Connection| forget_old(db, Some(7))] {
            restore(&db, &old).unwrap();
            assert!(on_disk(&dir, "phrase secrete"));
            erase(&db).unwrap();
            assert!(!on_disk(&dir, "phrase secrete"));
        }
    }

    #[test]
    fn erasing_the_history_keeps_the_numbers_and_leaves_no_text_on_disk() {
        let (dir, mut db) = db();
        record(&mut db, None, &phrase(Some("Mail"), "phrase secrete"), None).unwrap();
        record(&mut db, None, &phrase(Some("Mail"), "jamais gardee"), Some(0)).unwrap();
        forget_all(&db).unwrap();
        assert_eq!(stats(&db).unwrap().dictations.len(), 2);
        assert!(!on_disk(&dir, "phrase secrete"));
        assert!(!on_disk(&dir, "jamais gardee"));
    }

    #[test]
    fn fillers_add_up_over_the_day() {
        let (_dir, mut db) = db();
        for text in ["Du coup, oui", "Euh, du coup non"] {
            record(&mut db, None, &phrase(None, text), Some(0)).unwrap();
        }
        let mut found: Vec<_> = stats(&db).unwrap().fillers.into_iter().map(|f| (f.word, f.count)).collect();
        found.sort();
        assert_eq!(found, [("du coup".into(), 2), ("euh".into(), 1)]);
    }

    #[test]
    fn only_old_phrases_are_forgotten() {
        let (_dir, mut db) = db();
        record(&mut db, None, &phrase(None, "récente"), None).unwrap();
        restore(&db, &Phrase { id: 99, at: "2020-01-01T10:00:00".into(), ..phrase(None, "vieille") }).unwrap();
        forget_old(&db, None).unwrap();
        assert_eq!(texts(&db, PhraseQuery::default()).len(), 2);
        forget_old(&db, Some(7)).unwrap();
        assert_eq!(texts(&db, PhraseQuery::default()), ["récente"]);
    }

    #[test]
    fn an_app_keeps_its_icon_when_a_later_one_is_missing() {
        let (_dir, mut db) = db();
        let app = |icon: Option<&str>| ActiveApp { name: "Mail".into(), icon: icon.map(Into::into) };
        record(&mut db, Some(&app(Some("data:x"))), &phrase(Some("Mail"), "a"), None).unwrap();
        record(&mut db, Some(&app(None)), &phrase(Some("Mail"), "b"), None).unwrap();
        assert_eq!(app_icon(&db, "Mail").unwrap().as_deref(), Some("data:x"));
        assert_eq!(app_icon(&db, "Inconnue").unwrap(), None);
    }
}
