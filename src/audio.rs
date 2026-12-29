//! Microphone capture, and deciding whether anybody spoke.

use anyhow::{Context as _, Result, bail};
use cpal::traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub const RATE: usize = 16_000;
const FRAME: usize = RATE * 30 / 1000;

/// The loudness of the latest sound, for the pill and the tray icon.
#[derive(Clone, Default)]
pub struct Level(Arc<AtomicU32>);

impl Level {
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    /// The loudness to draw, from 0 to 1. Speech covers a wide range, so it
    /// follows the square root.
    pub fn shown(&self) -> f32 {
        (self.get().sqrt() * 3.0).clamp(0.0, 1.0)
    }

    fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Ordering::Relaxed);
    }
}

pub struct Recording {
    /// `None` when a test supplies a WAV file in place of the microphone.
    _stream: Option<cpal::Stream>,
    samples: Arc<Mutex<Vec<f32>>>,
    rate: u32,
}

impl Recording {
    pub fn start(level: &Level) -> Result<Self> {
        if let Some(path) = std::env::var_os("OPENFREE_AUDIO_FILE") {
            let bytes = std::fs::read(path)?;
            return Ok(Self {
                _stream: None,
                samples: Arc::new(Mutex::new(from_wav(&bytes)?)),
                rate: RATE as u32,
            });
        }
        let device = cpal::default_host()
            .default_input_device()
            .context("No microphone found")?;
        let config = device
            .default_input_config()
            .context("The microphone is unavailable")?;
        let samples = Arc::new(Mutex::new(Vec::new()));
        let stream = match config.sample_format() {
            SampleFormat::F32 => open::<f32>(&device, &config, &samples, level),
            SampleFormat::I16 => open::<i16>(&device, &config, &samples, level),
            SampleFormat::I32 => open::<i32>(&device, &config, &samples, level),
            other => bail!("The microphone uses an unsupported format ({other})"),
        }?;
        stream.play()?;
        Ok(Self {
            _stream: Some(stream),
            samples,
            rate: config.sample_rate(),
        })
    }

    pub fn finish(self) -> Vec<f32> {
        drop(self._stream);
        let samples = std::mem::take(&mut *self.samples.lock().unwrap());
        resample(&samples, self.rate as usize)
    }
}

fn open<T>(
    device: &cpal::Device,
    config: &cpal::SupportedStreamConfig,
    samples: &Arc<Mutex<Vec<f32>>>,
    level: &Level,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels() as usize;
    let samples = Arc::clone(samples);
    let level = level.clone();
    Ok(device.build_input_stream(
        (*config).into(),
        move |data: &[T], _: &cpal::InputCallbackInfo| {
            let mono = data.chunks(channels).map(|frame| {
                frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / channels as f32
            });
            let mut samples = samples.lock().unwrap();
            let start = samples.len();
            samples.extend(mono);
            level.set(rms(&samples[start..]));
        },
        |error| crate::config::log(&format!("microphone: {error}")),
        None,
    )?)
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// Averages each output sample over the input it covers, which keeps high
/// frequencies from folding back into the voice.
fn resample(samples: &[f32], rate: usize) -> Vec<f32> {
    if rate == RATE {
        return samples.to_vec();
    }
    let step = rate as f64 / RATE as f64;
    (0..(samples.len() as f64 / step) as usize)
        .map(|ix| {
            let start = (ix as f64 * step) as usize;
            let end = (((ix + 1) as f64 * step) as usize).clamp(start + 1, samples.len());
            samples[start..end].iter().sum::<f32>() / (end - start) as f32
        })
        .collect()
}

/// The speech model invents a sentence when it is given silence, so it must
/// only be given recordings with sound that rises above the room.
pub fn has_speech(samples: &[f32]) -> bool {
    let mut frames: Vec<f32> = samples
        .as_chunks::<FRAME>()
        .0
        .iter()
        .map(|f| rms(f))
        .collect();
    if frames.len() < 8 {
        return false;
    }
    let loud = |floor: f32, frames: &[f32]| frames.iter().filter(|f| **f > floor).count();
    let sorted = {
        frames.sort_by(f32::total_cmp);
        frames
    };
    let room = sorted[sorted.len() / 10];
    loud((room * 2.5).max(0.0012), &sorted) >= 5
}

/// A muted microphone sends next to nothing. Even a quiet room is louder.
pub fn is_muted(samples: &[f32]) -> bool {
    rms(samples) < 0.0001
}

/// The model takes 30 seconds at a time. Longer recordings are cut at
/// the quietest moment near the end of each piece.
pub fn split(samples: &[f32]) -> Vec<&[f32]> {
    const MOST: usize = 59 * RATE / 2;
    const LEAST: usize = 18 * RATE;
    let mut pieces = Vec::new();
    let mut rest = samples;
    while rest.len() > MOST {
        let quietest = (LEAST..MOST - 10 * FRAME)
            .step_by(FRAME)
            .min_by(|a, b| {
                rms(&rest[*a..*a + 10 * FRAME]).total_cmp(&rms(&rest[*b..*b + 10 * FRAME]))
            })
            .unwrap_or(LEAST);
        let (piece, tail) = rest.split_at(quietest + 5 * FRAME);
        pieces.push(piece);
        rest = tail;
    }
    pieces.push(rest);
    pieces
}

pub fn to_wav(samples: &[f32]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let mut wav = Vec::with_capacity(44 + size as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend((RATE as u32).to_le_bytes());
    wav.extend((RATE as u32 * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    for sample in samples {
        wav.extend(((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    wav
}

/// Reads the 16 kHz mono 16-bit files the tests use.
fn from_wav(bytes: &[u8]) -> Result<Vec<f32>> {
    let start = bytes
        .windows(4)
        .position(|name| name == b"data")
        .context("not a WAV file")?
        + 8;
    Ok(bytes[start..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair) as f32 / 32768.0)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(seconds: f32, volume: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|i| (i as f32 * 0.1).sin() * volume)
            .collect()
    }

    #[test]
    fn silence_and_steady_noise_are_not_speech() {
        assert!(!has_speech(&vec![0.0; RATE * 2]));
        assert!(!has_speech(&tone(2.0, 0.02)));
        assert!(!has_speech(&tone(0.1, 0.2)));
    }

    #[test]
    fn a_quiet_voice_is_speech() {
        let mut samples = tone(0.5, 0.0005);
        samples.extend(tone(0.5, 0.01));
        samples.extend(tone(0.5, 0.0005));
        assert!(has_speech(&samples));
    }

    #[test]
    fn long_recordings_are_cut_in_a_pause_and_lose_nothing() {
        let mut samples = tone(22.0, 0.2);
        samples.extend(vec![0.0; RATE / 2]);
        samples.extend(tone(60.0, 0.2));
        let pieces = split(&samples);
        assert_eq!(pieces.iter().map(|p| p.len()).sum::<usize>(), samples.len());
        assert!(pieces.iter().all(|p| p.len() <= 30 * RATE));
        let cut = pieces[0].len() as f32 / RATE as f32;
        assert!((22.0..22.5).contains(&cut), "cut at {cut}");
    }

    #[test]
    fn wav_survives_a_round_trip() {
        let samples = tone(0.1, 0.5);
        let back = from_wav(&to_wav(&samples)).unwrap();
        assert_eq!(back.len(), samples.len());
        assert!(samples.iter().zip(back).all(|(a, b)| (a - b).abs() < 0.001));
    }

    #[test]
    fn resampling_keeps_the_length_in_seconds() {
        assert_eq!(resample(&vec![0.5; 48_000], 48_000).len(), RATE);
        assert_eq!(resample(&vec![0.5; 44_100], 44_100).len(), RATE);
    }

    #[test]
    fn a_muted_microphone_is_not_a_quiet_room() {
        assert!(is_muted(&[0.00003; RATE]));
        assert!(!is_muted(&[0.0004; RATE]));
    }

    /// Needs a microphone, and keeps nothing it hears. Run it with
    /// `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_microphone_loses_no_sound() {
        for _ in 0..3 {
            let began = std::time::Instant::now();
            let recording = Recording::start(&Level::default()).unwrap();
            while recording.samples.lock().unwrap().is_empty() {
                assert!(began.elapsed().as_secs() < 3, "no sound arrived");
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let opened = began.elapsed();
            std::thread::sleep(std::time::Duration::from_secs(3));
            let samples = recording.finish();
            let heard = samples.len() as f32 / RATE as f32;
            println!(
                "opened in {opened:?}, heard {heard:.2} s, loudness {:.5}",
                rms(&samples)
            );
            assert!((2.85..3.3).contains(&heard), "{heard} s of 3");
        }
    }
}
