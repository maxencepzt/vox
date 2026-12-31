//! Catalogue des modèles, téléchargement vérifié, import et suppression.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use ureq::{config::ConfigBuilder, typestate::AgentScope};

pub const HOST: &str = "huggingface.co";
/// Premiers octets d'un modèle whisper.cpp (`ggml` en petit-boutiste).
const GGML_MAGIC: [u8; 4] = *b"lmgg";
/// Dossiers d'import ou de suppression en cours : jamais listés, balayés au démarrage.
const TEMP: &str = "tmp-";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Parakeet,
    Cohere,
    Whisper,
    /// Relit le texte, n'écoute pas.
    Cleanup,
}

struct RemoteFile {
    name: &'static str,
    size: u64,
    /// Absent pour les petits fichiers texte, dont Hugging Face ne publie pas l'empreinte.
    sha256: Option<&'static str>,
}

const fn file(name: &'static str, size: u64, sha256: &'static str) -> RemoteFile {
    RemoteFile { name, size, sha256: Some(sha256) }
}

const fn text(name: &'static str, size: u64) -> RemoteFile {
    RemoteFile { name, size, sha256: None }
}

pub struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    /// Dépôt et révision figés : le fichier reçu est toujours celui qui a été testé.
    repo: &'static str,
    revision: &'static str,
    files: &'static [RemoteFile],
}

/// Le seul modèle qui ne sert pas à dicter.
pub const CLEANUP: &str = "spokenly-cleanup-1";

const WHISPER_REPO: &str = "ggerganov/whisper.cpp";
const WHISPER_REV: &str = "5359861c739e955e79d9a303bcbc70fb988958b1";

pub const CATALOG: &[Entry] = &[
    Entry {
        id: "parakeet-v3",
        name: "Parakeet V3",
        kind: Kind::Parakeet,
        repo: "istupakov/parakeet-tdt-0.6b-v3-onnx",
        revision: "14bad591109f9512ad41f964d38c55b3c5d4a67e",
        files: &[
            file(
                "encoder-model.int8.onnx",
                636_386_400,
                "9aae7296cc0207f48dab8f983a8a359ec21cf7bdc224d0e70af1a817681cc441",
            ),
            file(
                "decoder_joint-model.int8.onnx",
                23_543_873,
                "4a4a463225c6fb65618ce2d26b4a38e825a372a170b7dcbc1cd23a3e6d6dc5b0",
            ),
            file("nemo128.onnx", 138_778, "52a876971ab68a567d3654ae5790234601146ca2808381204e00fdc5b99a3c07"),
            text("vocab.txt", 93_939),
        ],
    },
    Entry {
        id: "cohere",
        name: "Cohere Transcribe",
        kind: Kind::Cohere,
        repo: "cstr/cohere-transcribe-onnx-int4",
        revision: "2c870f89692c61348481884eb6e1222ec3ba25c9",
        files: &[
            file(
                "cohere-encoder.int4.onnx.data",
                1_844_879_360,
                "f5bffddbf657edff4b14e650926cdb39b62a8644feb9f6ee4e3287df38e7f900",
            ),
            file(
                "cohere-encoder.int4.onnx",
                6_153_388,
                "1bd619df7113a27d75b136ddc9f35d6b65131baeec15a7680ddda0c18c0b20a5",
            ),
            file(
                "cohere-decoder.int4.onnx.data",
                143_245_312,
                "ed9461dd2233c44cd86f56c0a4d17c089de317bdbdcf18dc92e44a8a0cf525b3",
            ),
            file(
                "cohere-decoder.int4.onnx",
                371_849,
                "f176a71e8b743d32bb8e4b8ec19bf70f367c5c3c93b08857826d8f5b60b6ad1e",
            ),
            text("tokens.txt", 207_437),
        ],
    },
    Entry {
        id: "whisper-turbo",
        name: "Whisper Large v3 Turbo",
        kind: Kind::Whisper,
        repo: WHISPER_REPO,
        revision: WHISPER_REV,
        files: &[file(
            "ggml-large-v3-turbo.bin",
            1_624_555_275,
            "1fc70f774d38eb169993ac391eea357ef47c88757ef72ee5943879b7e8e2bc69",
        )],
    },
    Entry {
        id: "whisper-turbo-q5",
        name: "Whisper Large v3 Turbo, allégé",
        kind: Kind::Whisper,
        repo: WHISPER_REPO,
        revision: WHISPER_REV,
        files: &[file(
            "ggml-large-v3-turbo-q5_0.bin",
            574_041_195,
            "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        )],
    },
    Entry {
        id: "whisper-small",
        name: "Whisper Small",
        kind: Kind::Whisper,
        repo: WHISPER_REPO,
        revision: WHISPER_REV,
        files: &[file(
            "ggml-small.bin",
            487_601_967,
            "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        )],
    },
    Entry {
        id: "whisper-tiny",
        name: "Whisper Tiny",
        kind: Kind::Whisper,
        repo: WHISPER_REPO,
        revision: WHISPER_REV,
        files: &[file("ggml-tiny.bin", 77_691_713, "be07e048e1e599ad46341c8d2a135645097a538221678b7acdd1b1919c6e1b21")],
    },
    Entry {
        id: CLEANUP,
        name: "Spokenly Cleanup 1",
        kind: Kind::Cleanup,
        repo: "spokenly/cleanup-1-gguf",
        revision: "79936c95e5c0ea9162ae7a435e64cb3127020e36",
        files: &[
            file(
                "cleanup-1-q8_0.gguf",
                639_442_784,
                "66509e0fe1578d2ac4b0773c79a6c83e8d6f218618dfe11e4532beacd999b6e8",
            ),
            // Sa licence demande que ces deux-là suivent le modèle.
            text("LICENSE", 11_358),
            text("NOTICE", 554),
        ],
    },
];

impl Entry {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Installed {
    pub id: String,
    pub size: u64,
    /// Nom du fichier d'origine pour un modèle importé, rien pour un modèle du catalogue.
    pub imported: Option<String>,
}

impl Installed {
    pub fn name(&self) -> &str {
        self.imported.as_deref().or(Store::entry(&self.id).map(|e| e.name)).unwrap_or(&self.id)
    }
}

#[derive(Debug, PartialEq)]
pub enum DownloadError {
    Cancelled,
    Failed(String),
}

impl<E: std::error::Error> From<E> for DownloadError {
    fn from(e: E) -> Self {
        Self::Failed(e.to_string())
    }
}

/// Dossier des modèles : un sous-dossier par modèle du catalogue, `import-<nom>` pour les autres.
pub struct Store {
    root: PathBuf,
}

impl Store {
    pub fn new(root: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&root)?;
        for dir in fs::read_dir(&root)?.flatten() {
            if dir.file_name().to_string_lossy().starts_with(TEMP) {
                let _ = fs::remove_dir_all(dir.path());
            }
        }
        Ok(Self { root })
    }

    pub fn entry(id: &str) -> Option<&'static Entry> {
        CATALOG.iter().find(|e| e.id == id)
    }

    pub fn list(&self) -> Vec<Installed> {
        let mut found: Vec<_> = CATALOG
            .iter()
            .filter(|e| self.root.join(e.id).is_dir())
            .map(|e| Installed { id: e.id.into(), size: e.size(), imported: None })
            .collect();
        for dir in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let id = dir.file_name().to_string_lossy().into_owned();
            if let Some(name) = id.strip_prefix("import-") {
                let size = fs::metadata(dir.path().join("model.bin")).map(|m| m.len()).unwrap_or(0);
                if size > 0 {
                    found.push(Installed { id: id.clone(), size, imported: Some(name.into()) });
                }
            }
        }
        found
    }

    /// Le moteur et le chemin à charger, si le modèle est installé.
    pub fn locate(&self, id: &str) -> Option<(Kind, PathBuf)> {
        if !self.list().iter().any(|m| m.id == id) {
            return None;
        }
        let dir = self.root.join(id);
        Some(match Self::entry(id) {
            Some(e) if matches!(e.kind, Kind::Whisper | Kind::Cleanup) => (e.kind, dir.join(e.files[0].name)),
            Some(e) => (e.kind, dir),
            None => (Kind::Whisper, dir.join("model.bin")),
        })
    }

    pub fn remove(&self, id: &str) -> std::io::Result<()> {
        // `id` vient de l'interface : seul un modèle listé peut être supprimé.
        if !self.list().iter().any(|m| m.id == id) {
            return Ok(());
        }
        // Renommé d'abord : un effacement à moitié fait ne laisse pas un modèle cassé dans la liste.
        let trash = self.root.join(format!("{TEMP}trash-{id}"));
        let _ = fs::remove_dir_all(&trash);
        fs::rename(self.root.join(id), &trash)?;
        // Ce qui résiste ici est effacé au prochain démarrage.
        let _ = fs::remove_dir_all(&trash);
        Ok(())
    }

    pub fn import(&self, source: &Path) -> Result<String, String> {
        let mut magic = [0; 4];
        File::open(source).and_then(|mut f| f.read_exact(&mut magic)).map_err(|_| "Fichier illisible".to_string())?;
        if magic != GGML_MAGIC {
            return Err("Ce fichier n'est pas un modèle whisper.cpp (.bin)".into());
        }
        let stem = source.file_stem().unwrap_or_default().to_string_lossy();
        let name: String =
            stem.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '-' }).collect();
        let id = format!("import-{name}");
        let dir = self.root.join(&id);
        if dir.exists() {
            return Err("Ce modèle est déjà importé".into());
        }
        let temp = self.root.join(format!("{TEMP}{id}"));
        if temp.exists() {
            return Err("Ce modèle est déjà en cours d'import".into());
        }
        let copied = fs::create_dir(&temp)
            .and_then(|()| fs::copy(source, temp.join("model.bin")))
            .and_then(|_| fs::rename(&temp, &dir));
        copied.map_err(|e| {
            let _ = fs::remove_dir_all(&temp);
            format!("Copie impossible : {e}")
        })?;
        Ok(id)
    }

    /// Télécharge dans un dossier `.part`, vérifie, puis renomme : un modèle listé est toujours complet.
    /// Un téléchargement interrompu reprend là où il s'est arrêté.
    pub fn download(
        &self,
        entry: &Entry,
        cancel: &AtomicBool,
        mut progress: impl FnMut(u64),
    ) -> Result<(), DownloadError> {
        let part = self.root.join(format!("{}.part", entry.id));
        fs::create_dir_all(&part)?;
        let agent = client(Duration::from_secs(30)).build().into();
        let mut before = 0;
        for f in entry.files {
            let url = format!("https://{HOST}/{}/resolve/{}/{}", entry.repo, entry.revision, f.name);
            fetch(&agent, &url, f, &part.join(f.name), cancel, |n| progress(before + n))?;
            before += f.size;
        }
        let target = self.root.join(entry.id);
        fs::rename(&part, &target)?;
        Ok(())
    }

    /// Efface un téléchargement abandonné.
    pub fn discard_partial(&self, entry: &Entry) {
        let _ = fs::remove_dir_all(self.root.join(format!("{}.part", entry.id)));
    }
}

/// `stall` : silence toléré du serveur. Au-delà, le réseau est tenu pour coupé.
fn client(stall: Duration) -> ConfigBuilder<AgentScope> {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(stall))
}

fn fetch(
    agent: &ureq::Agent,
    url: &str,
    file: &RemoteFile,
    path: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<(), DownloadError> {
    let mut have = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if have > file.size {
        fs::remove_file(path)?;
        have = 0;
    }
    if have < file.size {
        let mut request = agent.get(url);
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let response = request.call()?;
        // Un serveur qui ignore la reprise renvoie tout : on repart alors de zéro.
        let resumed = response.status() == 206;
        let mut out = File::options().create(true).write(true).append(resumed).truncate(!resumed).open(path)?;
        if !resumed {
            have = 0;
        }
        let mut body = response.into_body().into_reader();
        let mut buf = vec![0; 1 << 17];
        loop {
            let read = body.read(&mut buf);
            // Avant l'erreur éventuelle : une annulation pendant une coupure reste une annulation.
            if cancel.load(Ordering::Relaxed) {
                return Err(DownloadError::Cancelled);
            }
            let n = read?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            have += n as u64;
            progress(have);
        }
        out.sync_all()?;
    }
    verify(path, file)
}

fn verify(path: &Path, file: &RemoteFile) -> Result<(), DownloadError> {
    let mut source = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0; 1 << 20];
    let mut size = 0;
    loop {
        let n = source.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hash.update(&buf[..n]);
    }
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if size != file.size || file.sha256.is_some_and(|expected| expected != digest) {
        fs::remove_file(path)?;
        return Err(DownloadError::Failed(format!("{} est abîmé, relance le téléchargement", file.name)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("models")).unwrap();
        (dir, store)
    }

    #[test]
    fn a_partial_download_is_not_installed() {
        let (_dir, store) = store();
        fs::create_dir(store.root.join("whisper-tiny.part")).unwrap();
        assert_eq!(store.list(), []);
        assert!(store.locate("whisper-tiny").is_none());
    }

    #[test]
    fn a_damaged_file_is_refused_and_erased() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        // sha256 de « vox »
        let good = file("f", 3, "b675469b940b1853ca2b177b23048bc3275f45949864ce82cbdadc786109c192");
        fs::write(&path, "vox").unwrap();
        assert_eq!(verify(&path, &good), Ok(()));
        fs::write(&path, "vix").unwrap();
        assert!(verify(&path, &good).is_err());
        assert!(!path.exists());
    }

    #[test]
    fn import_accepts_only_whisper_models() {
        let (dir, store) = store();
        let bad = dir.path().join("notes.bin");
        fs::write(&bad, "bonjour tout le monde").unwrap();
        assert!(store.import(&bad).is_err());

        let good = dir.path().join("mon modèle.bin");
        fs::write(&good, b"lmggreste").unwrap();
        let id = store.import(&good).unwrap();
        assert_eq!(store.list()[0].imported.as_deref(), Some("mon-modèle"));
        assert_eq!(store.locate(&id).unwrap().0, Kind::Whisper);
        assert!(store.import(&good).is_err(), "un doublon doit être refusé");

        store.remove(&id).unwrap();
        assert_eq!(store.list(), []);
    }

    #[test]
    fn remove_ignores_paths_outside_the_store() {
        let (dir, store) = store();
        fs::write(dir.path().join("precieux"), "x").unwrap();
        store.remove("../").unwrap();
        store.remove("../precieux").unwrap();
        assert!(dir.path().join("precieux").exists());
    }

    #[test]
    fn leftovers_are_never_listed_and_swept_at_startup() {
        let (dir, store) = store();
        let source = dir.path().join("a.bin");
        fs::write(&source, b"lmggreste").unwrap();
        for leftover in ["tmp-import-a", "tmp-trash-import-a"] {
            fs::create_dir(store.root.join(leftover)).unwrap();
            fs::write(store.root.join(leftover).join("model.bin"), "x").unwrap();
        }
        let part = store.root.join("whisper-tiny.part");
        fs::create_dir(&part).unwrap();
        assert_eq!(store.list(), []);

        let store = Store::new(store.root).unwrap();
        assert!(part.exists(), "un téléchargement doit pouvoir reprendre");
        let id = store.import(&source).unwrap();
        store.remove(&id).unwrap();
        assert_eq!(fs::read_dir(&store.root).unwrap().count(), 1);
    }

    #[test]
    fn a_silent_server_stops_the_download_and_keeps_the_start() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/f", server.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut open = Vec::new();
            for stream in server.incoming() {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 1024]).unwrap();
                stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nvox").unwrap();
                // Gardée ouverte : le serveur se tait sans raccrocher.
                open.push(stream);
            }
        });
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        let agent = client(Duration::from_millis(200)).https_only(false).build().into();
        let cancel = AtomicBool::new(false);
        let stopped = fetch(&agent, &url, &text("f", 9), &path, &cancel, |_| ());
        assert!(matches!(stopped, Err(DownloadError::Failed(_))));
        assert_eq!(fs::read(&path).unwrap(), b"vox");

        let stopped = fetch(&agent, &url, &text("f", 9), &path, &cancel, |_| cancel.store(true, Ordering::Relaxed));
        assert_eq!(stopped, Err(DownloadError::Cancelled));
    }

    /// Test manuel : reprend un vrai téléchargement coupé au milieu, `cargo test -- --ignored`.
    #[test]
    #[ignore = "télécharge 78 Mo"]
    fn a_cancelled_download_resumes() {
        let (_dir, store) = store();
        let entry = Store::entry("whisper-tiny").unwrap();
        let cancel = AtomicBool::new(false);
        let stopped = store.download(entry, &cancel, |n| cancel.store(n > 10_000_000, Ordering::Relaxed));
        assert_eq!(stopped, Err(DownloadError::Cancelled));

        let mut first = None;
        store
            .download(entry, &AtomicBool::new(false), |n| {
                first.get_or_insert(n);
            })
            .unwrap();
        assert!(first.unwrap() > 10_000_000, "le début ne doit pas être retéléchargé");
        assert_eq!(store.list()[0].id, "whisper-tiny");
    }
}
