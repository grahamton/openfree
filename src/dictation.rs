//! From hotkey to pasted text. One thread records and another transcribes,
//! so a new dictation can start while the last one is still being written.

use crate::audio::{self, Level, Recording};
use crate::config::{Config, log};
use crate::engine::Model;
use crate::history::Dictation;
use crate::{paste, text};
use anyhow::Result;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    HoldPressed,
    HoldReleased,
    Toggle,
    PasteLast,
}

#[derive(Clone, Debug)]
pub enum Event {
    Listening,
    Working,
    Finished(Dictation, paste::Outcome),
    PastedLast(paste::Outcome),
    NothingHeard,
    Failed(String),
    Prepared,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Hold,
    Toggle,
}

pub type SharedConfig = Arc<RwLock<Config>>;
/// The text "paste last" uses. The workspace keeps it in step with edits.
pub type LastText = Arc<Mutex<Option<String>>>;

pub fn start(
    config: SharedConfig,
    last: LastText,
    level: Level,
    events: async_channel::Sender<Event>,
) -> Sender<Command> {
    let (commands, received) = channel();
    let (jobs, job_queue) = channel();
    std::thread::spawn({
        let events = events.clone();
        let last = Arc::clone(&last);
        move || record(&received, &jobs, &last, &level, &events)
    });
    std::thread::spawn(move || transcribe(&job_queue, &config, &last, &events));
    commands
}

enum Job {
    /// Recording has begun, so load the model now.
    Load,
    Write(Vec<f32>),
}

fn record(
    commands: &Receiver<Command>,
    jobs: &Sender<Job>,
    last: &LastText,
    level: &Level,
    events: &async_channel::Sender<Event>,
) {
    let mut active: Option<(Recording, Mode)> = None;
    for command in commands {
        let begin = match (command, &active) {
            (Command::HoldPressed, None) => Some(Mode::Hold),
            (Command::Toggle, None) => Some(Mode::Toggle),
            (Command::HoldReleased, Some((_, Mode::Hold)))
            | (Command::Toggle | Command::HoldPressed, Some((_, Mode::Toggle))) => {
                // People let go of the key as they say the last word.
                std::thread::sleep(Duration::from_millis(150));
                if let Some((recording, _)) = active.take() {
                    _ = events.send_blocking(Event::Working);
                    _ = jobs.send(Job::Write(recording.finish()));
                }
                None
            }
            (Command::PasteLast, _) => {
                let text = last.lock().unwrap().clone();
                _ = events.send_blocking(match text.map(|text| paste::paste(&text)) {
                    Some(outcome) => Event::PastedLast(outcome),
                    None => Event::Failed("No dictation to paste yet".into()),
                });
                None
            }
            _ => None,
        };
        if let Some(mode) = begin {
            _ = jobs.send(Job::Load);
            match Recording::start(level) {
                Ok(recording) => {
                    active = Some((recording, mode));
                    _ = events.send_blocking(Event::Listening);
                }
                Err(error) => {
                    log(&format!("recording: {error:#}"));
                    _ = events.send_blocking(Event::Failed(error.to_string()));
                }
            }
        }
    }
}

fn transcribe(
    jobs: &Receiver<Job>,
    config: &SharedConfig,
    last: &LastText,
    events: &async_channel::Sender<Event>,
) {
    let mut model: Option<Model> = None;
    prepare(config, events);
    loop {
        let idle = Duration::from_secs(config.read().unwrap().speech_idle_secs);
        let job = match jobs.recv_timeout(idle) {
            Ok(job) => job,
            Err(RecvTimeoutError::Timeout) => {
                // A long recording can outlast this. The model then loads
                // again when the recording ends.
                if model.take().is_some() {
                    log("speech model unloaded");
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let samples = match job {
            Job::Load => {
                if model.is_none() {
                    // Not held while the model loads, or Settings would freeze.
                    let config = config.read().unwrap().clone();
                    model = Model::speech(&config).ok();
                }
                continue;
            }
            Job::Write(samples) => samples,
        };
        let config = config.read().unwrap().clone();
        let started = Instant::now();
        let event = match write(&mut model, &samples, &config) {
            Ok(Some(heard)) => {
                let text = text::correct(&heard, &config.corrections);
                let written = started.elapsed();
                *last.lock().unwrap() = Some(text.clone());
                let outcome = paste::paste(&text);
                log(&format!(
                    "{:.1} s of sound written in {} ms, {outcome:?}",
                    samples.len() as f32 / audio::RATE as f32,
                    written.as_millis(),
                ));
                Event::Finished(Dictation::new(heard, text), outcome)
            }
            Ok(None) if audio::is_muted(&samples) => {
                Event::Failed("No sound from the microphone. Is it muted?".into())
            }
            Ok(None) => Event::NothingHeard,
            Err(error) => {
                log(&format!("transcription: {error:#}"));
                // Start fresh next time in case the model is stuck.
                model = None;
                Event::Failed(error.to_string())
            }
        };
        _ = events.send_blocking(event);
    }
}

fn write(model: &mut Option<Model>, samples: &[f32], config: &Config) -> Result<Option<String>> {
    if !audio::has_speech(samples) {
        return Ok(None);
    }
    let mut pieces = Vec::new();
    for piece in audio::split(samples) {
        if !audio::has_speech(piece) {
            continue;
        }
        if model.is_none() {
            *model = Some(Model::speech(config)?);
        }
        if let Some(model) = model {
            pieces.push(model.transcribe(&audio::to_wav(piece))?);
        }
    }
    pieces.retain(|piece| !piece.is_empty());
    Ok((!pieces.is_empty()).then(|| pieces.join(" ")))
}

/// Runs the model once on the very first launch, so the slow shader compile
/// doesn't land on the user's first dictation.
fn prepare(config: &SharedConfig, events: &async_channel::Sender<Event>) {
    crate::engine::device();
    if config.read().unwrap().speech_prepared {
        return;
    }
    let current = config.read().unwrap().clone();
    let result = Model::speech(&current)
        .and_then(|mut model| model.transcribe(&audio::to_wav(&vec![0.0; audio::RATE * 2])));
    match result {
        Ok(_) => {
            config.write().unwrap().speech_prepared = true;
            _ = events.send_blocking(Event::Prepared);
        }
        Err(error) => {
            log(&format!("preparing speech: {error:#}"));
            _ = events.send_blocking(Event::Failed(error.to_string()));
        }
    }
}
