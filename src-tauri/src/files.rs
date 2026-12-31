//! Transcription de fichiers, un par un, sans bloquer les dictées.

use crate::{
    audio, db, dictionary, media,
    settings::Settings,
    state::{said, state},
    text,
};
use rusqlite::{Connection, Row, params};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{Sender, channel},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Segment {
    pub start: f32,
    pub end: f32,
    pub text: String,
}

#[derive(Serialize)]
pub struct FileEntry {
    id: i64,
    name: String,
    at: String,
    seconds: f32,
    model: String,
    /// `running`, `done` ou `failed`.
    status: String,
    error: Option<String>,
    segments: Vec<Segment>,
}

struct Job {
    id: i64,
    path: PathBuf,
    model: String,
}

/// File d'attente des fichiers.
pub struct Files(Sender<Job>);

#[derive(Serialize, Clone)]
struct Progress {
    id: i64,
    percent: f32,
}

/// À appeler une fois au démarrage.
pub fn start(app: &AppHandle) -> rusqlite::Result<()> {
    state(app).db().execute(
        "UPDATE files SET status = 'failed', error = 'Interrompu à la fermeture de Vox' WHERE status = 'running'",
        [],
    )?;
    let (sender, jobs) = channel::<Job>();
    app.manage(Files(sender));
    let app = app.clone();
    std::thread::spawn(move || {
        for job in jobs {
            let result = transcribe(&app, &job);
            if let Err(e) = finish(&state(&app).db(), job.id, result) {
                eprintln!("fichiers : {e}");
            }
            let _ = app.emit("files", ());
        }
    });
    Ok(())
}

/// Une transcription est en cours.
pub fn busy(db: &Connection) -> rusqlite::Result<bool> {
    db.query_row("SELECT EXISTS (SELECT 1 FROM files WHERE status = 'running')", [], |r| r.get(0))
}

pub fn add(app: &AppHandle, paths: Vec<PathBuf>) -> Result<(), String> {
    let model = state(app).settings().model.filter(|id| state(app).models.locate(id).is_some());
    let model = model.ok_or("Télécharge un modèle pour transcrire un fichier.")?;
    for path in paths {
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let id = insert(&state(app).db(), &name, &model).map_err(said("Fichier non ajouté"))?;
        let job = Job { id, path, model: model.clone() };
        app.state::<Files>().0.send(job).map_err(said("Fichier non ajouté"))?;
    }
    app.emit("files", ()).map_err(said("Fichier non ajouté"))
}

/// Répond la durée et le texte. Rien si le fichier a été retiré de la liste entre-temps.
fn transcribe(app: &AppHandle, job: &Job) -> Result<Option<(f32, Vec<Segment>)>, String> {
    let wanted = || exists(&state(app).db(), job.id);
    if !wanted() {
        return Ok(None);
    }
    let samples = media::read(&job.path)?;
    let settings = state(app).settings();
    let mut segments = Vec::new();
    for range in audio::split_at_pauses(&samples) {
        if !wanted() {
            return Ok(None);
        }
        let offset = range.start as f32 / audio::RATE as f32;
        let end = range.end;
        let part = state(app)
            .engine_with(&job.model)?
            .transcribe_timed(&samples[range], settings.language.as_deref())
            .map_err(said("Transcription impossible"))?;
        segments.extend(part.into_iter().map(|s| Segment { start: s.start + offset, end: s.end + offset, ..s }));
        let percent = end as f32 / samples.len() as f32 * 100.0;
        let _ = app.emit("file-progress", Progress { id: job.id, percent });
        // Laisse passer une dictée qui attend le modèle.
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(Some((samples.len() as f32 / audio::RATE as f32, clean(segments, &settings))))
}

/// Applique le dictionnaire, soigne la ponctuation et retire les boucles, y compris une même phrase répétée d'un segment à l'autre.
fn clean(segments: Vec<Segment>, settings: &Settings) -> Vec<Segment> {
    let same = |a: &Segment, b: &Segment| text::key(&a.text) == text::key(&b.text);
    let mut kept = Vec::new();
    for run in segments.chunk_by(same) {
        if settings.collapse_loops && run.len() >= 3 {
            kept.push(Segment { end: run[run.len() - 1].end, ..run[0].clone() });
        } else {
            kept.extend_from_slice(run);
        }
    }
    for segment in &mut kept {
        if settings.collapse_loops {
            segment.text = text::collapse_loops(&segment.text).0;
        }
        segment.text =
            dictionary::replace(&dictionary::correct(&segment.text, &settings.words), &settings.replacements);
    }
    kept.retain(|s| !s.text.is_empty());
    let whole: Vec<&str> = kept.iter().map(|s| s.text.as_str()).collect();
    let french = text::language(&whole.join(" "), settings.language.as_deref()) == Some("fr");
    for segment in &mut kept {
        segment.text = text::punctuate(&segment.text, french);
    }
    kept
}

fn insert(db: &Connection, name: &str, model: &str) -> rusqlite::Result<i64> {
    let at = chrono::Local::now().format("%FT%T").to_string();
    db.execute(
        "INSERT INTO files (name, at, seconds, model, status, segments) VALUES (?1, ?2, 0, ?3, 'running', '[]')",
        params![name, at, model],
    )?;
    Ok(db.last_insert_rowid())
}

fn finish(db: &Connection, id: i64, result: Result<Option<(f32, Vec<Segment>)>, String>) -> rusqlite::Result<()> {
    match result {
        Ok(Some((seconds, segments))) => {
            let segments = serde_json::to_string(&segments).expect("des segments sont toujours sérialisables");
            db.execute(
                "UPDATE files SET status = 'done', seconds = ?2, segments = ?3 WHERE id = ?1",
                params![id, seconds, segments],
            )?;
        }
        Err(e) => {
            db.execute("UPDATE files SET status = 'failed', error = ?2 WHERE id = ?1", params![id, e])?;
        }
        Ok(None) => {}
    }
    Ok(())
}

fn exists(db: &Connection, id: i64) -> bool {
    db.query_row("SELECT 1 FROM files WHERE id = ?1", [id], |_| Ok(())).is_ok()
}

fn read(r: &Row) -> rusqlite::Result<FileEntry> {
    Ok(FileEntry {
        id: r.get(0)?,
        name: r.get(1)?,
        at: r.get(2)?,
        seconds: r.get(3)?,
        model: r.get(4)?,
        status: r.get(5)?,
        error: r.get(6)?,
        segments: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
    })
}

const COLUMNS: &str = "SELECT id, name, at, seconds, model, status, error, segments FROM files";

pub fn list(db: &Connection) -> rusqlite::Result<Vec<FileEntry>> {
    db.prepare(&format!("{COLUMNS} ORDER BY id DESC"))?.query_map([], read)?.collect()
}

pub fn get(db: &Connection, id: i64) -> rusqlite::Result<FileEntry> {
    db.query_row(&format!("{COLUMNS} WHERE id = ?1"), [id], read)
}

/// Retire un fichier de la liste. S'il est en cours, sa transcription s'arrête au morceau suivant.
pub fn forget(db: &Connection, id: i64) -> rusqlite::Result<()> {
    if db.execute("DELETE FROM files WHERE id = ?1", [id])? > 0 {
        db::wipe_journal(db)?;
    }
    Ok(())
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Txt,
    Srt,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Txt => "txt",
            Self::Srt => "srt",
        }
    }
}

impl FileEntry {
    pub fn suggested_name(&self, format: Format) -> String {
        let stem = Path::new(&self.name).file_stem().unwrap_or_default().to_string_lossy();
        format!("{stem}.{}", format.extension())
    }

    pub fn export(&self, format: Format, timestamps: bool) -> String {
        let clock = |seconds: f32, millis: bool| {
            let total = (seconds.max(0.0) * 1000.0).round() as u64;
            let (s, ms) = (total / 1000, total % 1000);
            let clock = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
            if millis { format!("{clock},{ms:03}") } else { clock }
        };
        let lines = self.segments.iter().enumerate().map(|(i, s)| match format {
            Format::Srt => {
                format!("{}\n{} --> {}\n{}\n\n", i + 1, clock(s.start, true), clock(s.end, true), s.text)
            }
            Format::Txt if timestamps => format!("[{}] {}\n", clock(s.start, false), s.text),
            Format::Txt => format!("{}\n", s.text),
        });
        lines.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segment(start: f32, text: &str) -> Segment {
        Segment { start, end: start + 1.5, text: text.into() }
    }

    #[test]
    fn a_sentence_looping_over_segments_is_kept_once() {
        let segments = vec![
            segment(0.0, "Bonjour."),
            segment(2.0, "Merci."),
            segment(4.0, "merci"),
            segment(6.0, "Merci\u{a0}!"),
            segment(8.0, "Oui."),
            segment(10.0, "Oui."),
        ];
        let kept = clean(segments.clone(), &Settings::default());
        assert_eq!(kept.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["Bonjour.", "Merci.", "Oui.", "Oui."]);
        assert_eq!((kept[1].start, kept[1].end), (2.0, 7.5));
        let untouched = Settings { collapse_loops: false, ..Default::default() };
        assert_eq!(clean(segments.clone(), &untouched), segments);
    }

    #[test]
    fn a_file_goes_from_the_list_to_an_export() {
        let dir = tempfile::tempdir().unwrap();
        let db = crate::db::open(&dir.path().join("vox.db")).unwrap();
        let id = insert(&db, "réunion.m4a", "parakeet-v3").unwrap();
        finish(&db, id, Ok(Some((3700.0, vec![segment(0.0, "Bonjour."), segment(3661.25, "Fin.")])))).unwrap();
        let file = get(&db, id).unwrap();
        assert_eq!(file.suggested_name(Format::Srt), "réunion.srt");
        assert_eq!(file.export(Format::Txt, true), "[00:00:00] Bonjour.\n[01:01:01] Fin.\n");
        assert_eq!(
            file.export(Format::Srt, false),
            "1\n00:00:00,000 --> 00:00:01,500\nBonjour.\n\n2\n01:01:01,250 --> 01:01:02,750\nFin.\n\n"
        );
        forget(&db, id).unwrap();
        let journal = std::fs::metadata(dir.path().join("vox.db-wal")).unwrap();
        assert_eq!(journal.len(), 0, "le texte ne doit pas rester dans le journal");
        finish(&db, id, Err("trop tard".into())).unwrap();
        assert!(list(&db).unwrap().is_empty());
    }
}
