//! Lecture du son d'un fichier audio ou vidéo, ramené en mono 16 kHz.

use crate::audio;
use std::{fs::File, path::Path};
use symphonia::core::{
    codecs::audio::AudioDecoderOptions,
    errors::Error,
    formats::{FormatOptions, TrackType, probe::Hint},
    io::MediaSourceStream,
    meta::MetadataOptions,
};

pub const EXTENSIONS: [&str; 9] = ["mp3", "m4a", "wav", "mp4", "mov", "flac", "ogg", "aac", "mkv"];

/// Durée convertie d'un coup, en secondes : le son d'origine ne tient pas toujours en mémoire.
const BLOCK: usize = 60;

// shortcut: garde tout le son converti en mémoire, 230 Mo par heure. Lire par morceaux si on vise des journées entières.
pub fn read(path: &Path) -> Result<Vec<f32>, String> {
    let unknown = |e: Error| match e {
        Error::IoError(e) => format!("Fichier illisible : {e}"),
        _ => "Format non pris en charge".to_owned(),
    };
    let file = File::open(path).map_err(|e| format!("Fichier illisible : {e}"))?;
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(extension);
    }
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
        .map_err(unknown)?;
    let track = format.default_track(TrackType::Audio).ok_or("Aucun son dans ce fichier")?;
    let id = track.id;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or("Format non pris en charge")?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|_| "Format non pris en charge")?;

    let (mut out, mut pending, mut frames, mut rate) = (Vec::new(), Vec::new(), Vec::<f32>::new(), 0);
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            // Un fichier coupé net reste utile jusqu'à la coupure.
            Err(_) if !out.is_empty() || !pending.is_empty() => break,
            Err(e) => return Err(unknown(e)),
        };
        if packet.track_id != id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(unknown(e)),
        };
        let now = decoded.spec().rate() as usize;
        if now != rate {
            out.extend(audio::resample(std::mem::take(&mut pending), rate)?);
            rate = now;
        }
        let channels = decoded.num_planes().max(1);
        decoded.copy_to_vec_interleaved(&mut frames);
        pending.extend(frames.chunks(channels).map(|f| f.iter().sum::<f32>() / channels as f32));
        while pending.len() >= BLOCK * rate {
            let rest = pending.split_off(BLOCK * rate);
            out.extend(audio::resample(std::mem::replace(&mut pending, rest), rate)?);
        }
    }
    out.extend(audio::resample(pending, rate)?);
    if out.is_empty() { Err("Aucun son dans ce fichier".into()) } else { Ok(out) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un WAV stéréo 16 bits d'une note de 440 Hz.
    fn wav(rate: u32, seconds: u32) -> Vec<u8> {
        let size = rate * seconds * 4;
        let mut bytes = Vec::new();
        bytes.extend(b"RIFF");
        bytes.extend((36 + size).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend([1, 0, 2, 0]);
        bytes.extend(rate.to_le_bytes());
        bytes.extend((rate * 4).to_le_bytes());
        bytes.extend([4, 0, 16, 0]);
        bytes.extend(b"data");
        bytes.extend(size.to_le_bytes());
        for i in 0..rate * seconds {
            let s = ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 16_000.0) as i16;
            bytes.extend(s.to_le_bytes());
            bytes.extend(s.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn a_file_longer_than_a_block_keeps_its_length_and_pitch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("note.wav");
        std::fs::write(&path, wav(44_100, 61)).unwrap();
        let samples = read(&path).unwrap();
        assert_eq!(samples.len(), 61 * audio::RATE);
        // Une seconde à cheval sur la jointure entre deux blocs.
        let middle = &samples[59 * audio::RATE + audio::RATE / 2..][..audio::RATE];
        let crossings = middle.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((438..=442).contains(&crossings), "{crossings}");
    }

    /// Test manuel : `VOX_TEST_MEDIA=<dossier> cargo test -- --ignored every_file`
    #[test]
    #[ignore = "demande un dossier de fichiers audio et vidéo"]
    fn every_file_of_a_folder_is_read() {
        for file in std::fs::read_dir(std::env::var("VOX_TEST_MEDIA").unwrap()).unwrap() {
            let path = file.unwrap().path();
            let samples = read(&path).unwrap_or_else(|e| panic!("{} : {e}", path.display()));
            println!("{} : {:.2} s", path.display(), samples.len() as f32 / audio::RATE as f32);
            assert!(!audio::is_silent(&samples));
        }
    }

    #[test]
    fn a_file_without_sound_is_refused_with_a_clear_message() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.mp3");
        std::fs::write(&path, "du texte, pas du son").unwrap();
        assert!(read(&path).is_err());
        assert!(read(&dir.path().join("absent.wav")).unwrap_err().starts_with("Fichier illisible"));
    }
}
