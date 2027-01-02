//! Un seul modèle chargé à la fois, gardé en mémoire entre deux dictées.

use crate::{audio, files::Segment, models::Kind};
use std::path::Path;
use transcribe_rs::{
    SpeechModel, TranscribeError, TranscribeOptions, TranscriptionResult,
    onnx::{
        Quantization,
        cohere::CohereModel,
        parakeet::{ParakeetModel, ParakeetParams, TimestampGranularity},
    },
    whisper_cpp::{WhisperEngine, WhisperInferenceParams},
};

enum Loaded {
    Parakeet(Box<ParakeetModel>),
    Cohere(Box<CohereModel>),
    Whisper(Box<WhisperEngine>),
}

#[derive(Default)]
pub struct Engine {
    current: Option<(String, Loaded)>,
}

impl Engine {
    pub fn has(&self, id: &str) -> bool {
        self.current.as_ref().is_some_and(|(loaded, _)| loaded == id)
    }

    pub fn load(&mut self, id: &str, kind: Kind, path: &Path) -> Result<(), TranscribeError> {
        if self.has(id) {
            return Ok(());
        }
        // Libère l'ancien modèle avant : deux gros modèles ne tiennent pas partout en mémoire.
        self.current = None;
        let model = match kind {
            Kind::Parakeet => Loaded::Parakeet(Box::new(ParakeetModel::load(path, &Quantization::Int8)?)),
            Kind::Cohere => Loaded::Cohere(Box::new(CohereModel::load(path, &Quantization::Int4)?)),
            Kind::Whisper => Loaded::Whisper(Box::new(WhisperEngine::load(path)?)),
            Kind::Cleanup => return Err(TranscribeError::Config("ce modèle ne sait pas écouter".into())),
        };
        self.current = Some((id.into(), model));
        Ok(())
    }

    pub fn unload(&mut self, id: &str) {
        if self.has(id) {
            self.current = None;
        }
    }

    /// `samples` : 16 kHz, mono. `language` vide laisse le modèle deviner.
    pub fn transcribe(&mut self, samples: &[f32], language: Option<&str>) -> Result<String, TranscribeError> {
        let mut parts = Vec::new();
        for range in audio::split_at_pauses(samples) {
            let text = self.transcribe_part(&samples[range], language)?.text;
            if !text.trim().is_empty() {
                parts.push(text.trim().to_owned());
            }
        }
        Ok(parts.join(" "))
    }

    /// Un seul morceau de `split_at_pauses`, avec le moment où chaque phrase est dite.
    pub fn transcribe_timed(
        &mut self,
        samples: &[f32],
        language: Option<&str>,
    ) -> Result<Vec<Segment>, TranscribeError> {
        let result = self.transcribe_part(samples, language)?;
        let Some(segments) = result.segments else {
            return Ok(spread(&result.text, samples.len() as f32 / audio::RATE as f32));
        };
        let segments = segments.into_iter().map(|s| Segment { start: s.start, end: s.end, text: s.text.trim().into() });
        Ok(respace(&result.text, segments.collect()))
    }

    fn transcribe_part(
        &mut self,
        samples: &[f32],
        language: Option<&str>,
    ) -> Result<TranscriptionResult, TranscribeError> {
        let Some((_, model)) = &mut self.current else {
            return Err(TranscribeError::Config("aucun modèle chargé".into()));
        };
        let language = language.map(str::to_owned);
        match model {
            Loaded::Parakeet(m) => {
                let timestamp_granularity = Some(TimestampGranularity::Segment);
                m.transcribe_with(samples, &ParakeetParams { language, timestamp_granularity })
            }
            Loaded::Cohere(m) => m.transcribe(samples, &TranscribeOptions { language, ..Default::default() }),
            Loaded::Whisper(m) => m.transcribe_with(
                samples,
                &WhisperInferenceParams {
                    // whisper.cpp suppose l'anglais si on ne demande rien.
                    language: language.or_else(|| Some("auto".into())),
                    ..Default::default()
                },
            ),
        }
    }
}

/// Reprend les espaces du texte complet : Parakeet les perd devant les nombres dans ses segments (« le15 »).
fn respace(text: &str, segments: Vec<Segment>) -> Vec<Segment> {
    let letters = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    if letters(text) != segments.iter().map(|s| letters(&s.text)).collect::<String>() {
        return segments;
    }
    let mut rest = text.chars();
    let respaced = segments.into_iter().map(|segment| {
        let mut left = letters(&segment.text).chars().count();
        let part: String = rest
            .by_ref()
            .take_while(|c| {
                left -= usize::from(!c.is_whitespace());
                left > 0
            })
            .collect();
        // `take_while` a consommé la dernière lettre sans la rendre.
        let last = segment.text.chars().next_back();
        Segment { text: part.trim_start().chars().chain(last).collect(), ..segment }
    });
    respaced.collect()
}

/// Répartit les phrases sur la durée, selon leur longueur, pour un modèle qui ne donne aucun repère de temps.
fn spread(text: &str, seconds: f32) -> Vec<Segment> {
    let total = text.chars().count().max(1) as f32;
    let mut done = 0;
    let mut segments = Vec::new();
    for sentence in text.split_inclusive(['.', '?', '!']) {
        let start = done as f32 / total * seconds;
        done += sentence.chars().count();
        let end = done as f32 / total * seconds;
        // « 3.5 » ou « ... » ne finissent pas une phrase.
        let glued = !sentence.starts_with(char::is_whitespace);
        match segments.last_mut() {
            Some(Segment { end: last, text, .. }) if glued => {
                text.push_str(sentence);
                *last = end;
            }
            _ => segments.push(Segment { start, end, text: sentence.to_owned() }),
        }
    }
    for segment in &mut segments {
        segment.text = segment.text.trim().to_owned();
    }
    segments.retain(|s| !s.text.is_empty());
    segments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Store;

    #[test]
    fn sentences_without_timestamps_are_spread_over_the_duration() {
        let segments = spread("Il vaut 3.5. Vraiment ?", 23.0);
        let found: Vec<_> = segments.iter().map(|s| (s.start, s.end, s.text.as_str())).collect();
        assert_eq!(found, [(0.0, 12.0, "Il vaut 3.5."), (12.0, 23.0, "Vraiment ?")]);
        assert!(spread(" ", 3.0).is_empty());
    }

    #[test]
    fn segments_get_back_the_spaces_of_the_full_text() {
        let segment = |text: &str| Segment { start: 0.0, end: 1.0, text: text.into() };
        let texts = |text, segments| respace(text, segments).into_iter().map(|s| s.text).collect::<Vec<_>>();
        let found = texts(" Avant le 15. À 3 h.", vec![segment("Avant le15."), segment("À3 h.")]);
        assert_eq!(found, ["Avant le 15.", "À 3 h."]);
        assert_eq!(texts("Autre texte", vec![segment("Avant le15.")]), ["Avant le15."]);
    }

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
            for range in audio::split_at_pauses(&samples) {
                for s in engine.transcribe_timed(&samples[range], Some("fr")).unwrap() {
                    println!("  {:.1} à {:.1} : {}", s.start, s.end, s.text);
                }
            }
            assert!(text.to_lowercase().contains("bonjour"), "{text}");
        }
    }
}
