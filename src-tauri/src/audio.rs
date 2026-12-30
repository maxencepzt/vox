//! Capture du micro, ramenée en mono 16 kHz, le format attendu par les modèles.

use cpal::{
    ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rubato::{Fft, FixedSync, Resampler, audioadapter::Adapter, audioadapter_buffers::direct::SequentialSliceOfVecs};
use serde::Serialize;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

pub const RATE: usize = 16_000;

#[derive(Serialize)]
pub struct Microphone {
    pub id: String,
    pub name: String,
}

pub fn microphones() -> Vec<Microphone> {
    let devices = cpal::default_host().input_devices().into_iter().flatten();
    devices
        .filter_map(|d| {
            let name = d.description().ok()?.name().to_owned();
            Some(Microphone { id: d.id().ok()?.to_string(), name })
        })
        .collect()
}

pub struct Recording {
    stream: Stream,
    started: Instant,
    lost: Arc<AtomicBool>,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: usize,
}

impl Recording {
    /// `microphone` absent ou débranché : le micro par défaut du système prend le relais.
    pub fn start(microphone: Option<&str>) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = microphone
            .and_then(|id| host.device_by_id(&id.parse().ok()?))
            .or_else(|| host.default_input_device())
            .ok_or("Aucun micro trouvé")?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let samples = Arc::new(Mutex::new(Vec::new()));
        let lost = Arc::new(AtomicBool::new(false));
        let build = match config.sample_format() {
            SampleFormat::F32 => open::<f32>,
            SampleFormat::I16 => open::<i16>,
            SampleFormat::I32 => open::<i32>,
            SampleFormat::U16 => open::<u16>,
            SampleFormat::U8 => open::<u8>,
            other => return Err(format!("Format de micro inconnu : {other}")),
        };
        let stream = build(&device, config.config(), samples.clone(), lost.clone()).map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self { stream, started: Instant::now(), lost, samples, rate: config.sample_rate() as usize })
    }

    /// Volume des derniers instants, de 0 (silence) à 1 (voix forte).
    pub fn level(&self) -> f32 {
        let samples = self.samples.lock().unwrap();
        let recent = &samples[samples.len().saturating_sub(self.rate / 16)..];
        let power = recent.iter().map(|s| s * s).sum::<f32>() / recent.len().max(1) as f32;
        // Une voix normale tient entre -50 et -10 décibels.
        ((10.0 * power.max(1e-9).log10() + 50.0) / 40.0).clamp(0.0, 1.0)
    }

    pub fn seconds(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    /// Le micro a été débranché ou coupé par le système : plus aucun son n'arrivera.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    pub fn finish(self) -> Result<Vec<f32>, String> {
        drop(self.stream);
        let samples = std::mem::take(&mut *self.samples.lock().unwrap());
        resample(samples, self.rate)
    }
}

fn open<T: SizedSample>(
    device: &cpal::Device,
    config: StreamConfig,
    samples: Arc<Mutex<Vec<f32>>>,
    lost: Arc<AtomicBool>,
) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            let mono =
                data.chunks(channels).map(|f| f.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / channels as f32);
            samples.lock().unwrap().extend(mono);
        },
        move |e| {
            eprintln!("micro : {e}");
            let harmless = [ErrorKind::DeviceChanged, ErrorKind::RealtimeDenied, ErrorKind::Xrun];
            if !harmless.contains(&e.kind()) {
                lost.store(true, Ordering::Relaxed);
            }
        },
        None,
    )
}

/// Le micro n'a envoyé que des zéros : coupé, ou refusé par le système.
pub fn is_silent(samples: &[f32]) -> bool {
    samples.iter().all(|s| s.abs() < 1e-4)
}

pub fn resample(samples: Vec<f32>, rate: usize) -> Result<Vec<f32>, String> {
    if rate == RATE || samples.is_empty() {
        return Ok(samples);
    }
    let length = samples.len();
    let input = [samples];
    let input = SequentialSliceOfVecs::new(&input, 1, length).map_err(|e| e.to_string())?;
    let output = Fft::<f32>::new(rate, RATE, 1024, 1, FixedSync::Input)
        .map_err(|e| e.to_string())?
        .process_all(&input, length, None)
        .map_err(|e| e.to_string())?;
    Ok((0..output.frames()).filter_map(|i| output.read_sample(0, i)).collect())
}

/// Coupe un long enregistrement aux silences : les modèles perdent le fil au-delà d'une trentaine de secondes.
/// Répond les bornes de chaque morceau, qui couvrent tout l'enregistrement.
pub fn split_at_pauses(samples: &[f32]) -> Vec<std::ops::Range<usize>> {
    const LONGEST: usize = 28 * RATE;
    const SEARCH: usize = 8 * RATE;
    const FRAME: usize = RATE / 10;
    let mut parts = Vec::new();
    let mut start = 0;
    while samples.len() - start > LONGEST {
        let from = start + LONGEST - SEARCH;
        let energy = |frame: usize| -> f32 { samples[from + frame * FRAME..][..FRAME].iter().map(|s| s * s).sum() };
        let quietest = (0..SEARCH / FRAME).min_by(|a, b| energy(*a).total_cmp(&energy(*b))).unwrap_or(0);
        let end = from + quietest * FRAME + FRAME / 2;
        parts.push(start..end);
        start = end;
    }
    parts.push(start..samples.len());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: usize, seconds: usize) -> Vec<f32> {
        (0..rate * seconds).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 0.5).collect()
    }

    #[test]
    fn resampling_keeps_duration_and_pitch() {
        let out = resample(tone(48_000, 2), 48_000).unwrap();
        assert_eq!(out.len(), 2 * RATE);
        let middle = &out[RATE / 2..RATE * 3 / 2];
        let crossings = middle.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((439..=441).contains(&crossings), "{crossings} périodes au lieu de 440");
    }

    #[test]
    fn a_long_recording_is_cut_in_the_pause() {
        let mut samples = tone(RATE, 50);
        samples[24 * RATE..25 * RATE].fill(0.0);
        let parts = split_at_pauses(&samples);
        assert_eq!(parts.len(), 2);
        assert!((24 * RATE..25 * RATE).contains(&parts[0].end));
        assert_eq!((parts[1].start, parts[1].end), (parts[0].end, samples.len()));
    }

    #[test]
    fn a_short_recording_stays_whole() {
        assert_eq!(split_at_pauses(&tone(RATE, 3)).as_slice(), std::slice::from_ref(&(0..3 * RATE)));
        assert_eq!(split_at_pauses(&[]).len(), 1);
    }

    #[test]
    fn only_a_dead_microphone_is_silent() {
        assert!(is_silent(&[0.0; 100]));
        assert!(!is_silent(&[0.0, 0.002, 0.0]));
    }
}
