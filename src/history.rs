//! The log of recent dictations. Text only: no audio is ever saved.

use crate::config::{data_dir, log, write_whole};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

pub const RAW: &str = "Raw";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dictation {
    pub id: Uuid,
    pub at: Timestamp,
    /// Exactly what the speech model wrote. Never changed.
    pub heard: String,
    pub text: String,
    /// The cleanup level `text` came from.
    pub level: String,
    /// True once the user has typed in `text` since that level was applied.
    #[serde(default)]
    pub edited: bool,
    #[serde(default)]
    pub pinned: bool,
    /// What a cleanup replaced, so it can be undone.
    #[serde(default)]
    pub before: Option<Before>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Before {
    pub text: String,
    pub level: String,
    pub edited: bool,
}

impl Dictation {
    pub fn new(heard: String, text: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            at: Timestamp::now(),
            heard,
            text,
            level: RAW.into(),
            edited: false,
            pinned: false,
            before: None,
        }
    }

    pub fn apply(&mut self, level: &str, text: String) {
        self.before = Some(Before {
            text: std::mem::replace(&mut self.text, text),
            level: std::mem::replace(&mut self.level, level.into()),
            edited: std::mem::take(&mut self.edited),
        });
    }

    pub fn undo(&mut self) {
        if let Some(before) = self.before.take() {
            self.text = before.text;
            self.level = before.level;
            self.edited = before.edited;
        }
    }
}

/// Newest first.
#[derive(Default)]
pub struct History {
    pub entries: Vec<Dictation>,
}

impl History {
    fn path() -> PathBuf {
        data_dir().join("log.json")
    }

    pub fn load(keep_days: u32) -> Self {
        let mut history = Self::default();
        if let Ok(json) = std::fs::read(Self::path()) {
            match serde_json::from_slice(&json) {
                Ok(entries) => history.entries = entries,
                Err(error) => {
                    log(&format!("log.json could not be read: {error}"));
                    _ = std::fs::copy(Self::path(), Self::path().with_extension("broken.json"));
                }
            }
        }
        if history.forget_old(keep_days, Timestamp::now()) {
            history.save();
        }
        history
    }

    pub fn save(&self) {
        let saved = serde_json::to_vec_pretty(&self.entries)
            .map_err(Into::into)
            .and_then(|json| write_whole(&Self::path(), &json));
        if let Err(error) = saved {
            log(&format!("log.json could not be saved: {error}"));
        }
    }

    /// Returns true when anything was removed.
    pub fn forget_old(&mut self, keep_days: u32, now: Timestamp) -> bool {
        let oldest = now.as_second() - i64::from(keep_days) * 86_400;
        let count = self.entries.len();
        self.entries
            .retain(|entry| entry.pinned || entry.at.as_second() >= oldest);
        self.entries.len() != count
    }

    pub fn get(&self, id: Uuid) -> Option<&Dictation> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn get_mut(&mut self, id: Uuid) -> Option<&mut Dictation> {
        self.entries.iter_mut().find(|entry| entry.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_dictations_go_and_pinned_ones_stay() {
        let now = Timestamp::now();
        let aged = |days: i64, pinned| Dictation {
            at: Timestamp::from_second(now.as_second() - days * 86_400).unwrap(),
            pinned,
            ..Dictation::new("a".into(), "a".into())
        };
        let mut history = History {
            entries: vec![
                aged(1, false),
                aged(6, false),
                aged(8, false),
                aged(30, true),
            ],
        };
        assert!(history.forget_old(7, now));
        assert_eq!(history.entries.len(), 3);
        assert!(!history.forget_old(7, now));
    }

    #[test]
    fn undo_brings_back_an_edit_that_a_cleanup_replaced() {
        let mut entry = Dictation::new("heard".into(), "heard".into());
        entry.text = "my edit".into();
        entry.edited = true;
        entry.apply("Polished", "polished".into());
        assert_eq!((entry.text.as_str(), entry.edited), ("polished", false));
        entry.undo();
        assert_eq!(
            (entry.text.as_str(), entry.level.as_str()),
            ("my edit", RAW)
        );
        assert!(entry.edited);
        assert_eq!(entry.heard, "heard");
    }
}
