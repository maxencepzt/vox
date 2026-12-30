//! Un seul modèle chargé à la fois, gardé en mémoire entre deux dictées.

use crate::{audio, models::Kind};
use std::path::Path;
use transcribe_rs::{
    SpeechModel, TranscribeError, TranscribeOptions,
    onnx::{Quantization, cohere::CohereModel, parakeet::ParakeetModel},
    whisper_cpp::{WhisperEngine, WhisperInferenceParams},
};

enum Loaded {
    Onnx(Box<dyn SpeechModel>),
    Whisper(Box<WhisperEngine>),
}

#[derive(Default)]
pub struct Engine {
    current: Option<(String, Loaded)>,
}

impl Engine {
    pub fn load(&mut self, id: &str, kind: Kind, path: &Path) -> Result<(), TranscribeError> {
        if self.current.as_ref().is_some_and(|(loaded, _)| loaded == id) {
            return Ok(());
        }
        // Libère l'ancien modèle avant : deux gros modèles ne tiennent pas partout en mémoire.
        self.current = None;
        let model = match kind {
            Kind::Parakeet => Loaded::Onnx(Box::new(ParakeetModel::load(path, &Quantization::Int8)?)),
            Kind::Cohere => Loaded::Onnx(Box::new(CohereModel::load(path, &Quantization::Int4)?)),
            Kind::Whisper => Loaded::Whisper(Box::new(WhisperEngine::load(path)?)),
        };
        self.current = Some((id.into(), model));
        Ok(())
    }

    pub fn unload(&mut self, id: &str) {
        if self.current.as_ref().is_some_and(|(loaded, _)| loaded == id) {
            self.current = None;
        }
    }

    /// `samples` : 16 kHz, mono. `language` vide laisse le modèle deviner.
    pub fn transcribe(&mut self, samples: &[f32], language: Option<&str>) -> Result<String, TranscribeError> {
        let mut parts = Vec::new();
        for range in audio::split_at_pauses(samples) {
            let text = self.transcribe_part(&samples[range], language)?;
            if !text.is_empty() {
                parts.push(text);
            }
        }
        Ok(parts.join(" "))
    }

    fn transcribe_part(&mut self, samples: &[f32], language: Option<&str>) -> Result<String, TranscribeError> {
        let Some((_, model)) = &mut self.current else {
            return Err(TranscribeError::Config("aucun modèle chargé".into()));
        };
        let language = language.map(str::to_owned);
        let result = match model {
            Loaded::Onnx(m) => m.transcribe(samples, &TranscribeOptions { language, ..Default::default() })?,
            Loaded::Whisper(m) => m.transcribe_with(
                samples,
                &WhisperInferenceParams {
                    // whisper.cpp suppose l'anglais si on ne demande rien.
                    language: language.or_else(|| Some("auto".into())),
                    ..Default::default()
                },
            )?,
        };
        Ok(result.text.trim().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Store;

    /// Test manuel, avec de vrais modèles déjà téléchargés :
    /// `VOX_TEST_MODELS=<dossier> VOX_TEST_WAV=<wav 16 kHz mono> cargo test --release -- --ignored --nocapture`
    #[test]
    #[ignore = "demande des modèles téléchargés"]
    fn every_installed_model_transcribes_french() {
        let store = Store::new(std::env::var("VOX_TEST_MODELS").unwrap().into()).unwrap();
        let wav = std::env::var("VOX_TEST_WAV").unwrap();
        let samples = transcribe_rs::audio::read_wav_samples(Path::new(&wav)).unwrap();
        let mut engine = Engine::default();
        for model in store.list() {
            let (kind, path) = store.locate(&model.id).unwrap();
            engine.load(&model.id, kind, &path).unwrap();
            let start = std::time::Instant::now();
            let text = engine.transcribe(&samples, Some("fr")).unwrap();
            println!("{} en {:?} : {text}", model.id, start.elapsed());
            assert!(text.to_lowercase().contains("bonjour"), "{text}");
        }
    }
}
