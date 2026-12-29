//! Settings, kept as one JSON file.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hold_hotkey: String,
    pub toggle_hotkey: String,
    pub paste_last_hotkey: String,
    pub workspace_hotkey: String,
    /// One per line: `Riverlab` or `kubectl: cube cuddle, cube control`.
    pub corrections: String,
    /// One per line: `Email: Turn this into a short, friendly email.`
    pub prompts: String,
    pub appearance: Appearance,
    pub keep_days: u32,
    /// The tray icon shows the same stages, so the pill can be turned off.
    pub show_pill: bool,
    pub start_on_login: bool,
    pub models_dir: PathBuf,
    /// Relative to `models_dir`.
    pub cleanup_model: PathBuf,
    /// Seconds without dictation before the speech model leaves memory.
    pub speech_idle_secs: u64,
    /// The first ever run compiles GPU shaders, which takes several seconds.
    pub speech_prepared: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hold_hotkey: "Ctrl+Shift+Space".into(),
            toggle_hotkey: "Ctrl+Shift+Alt+Space".into(),
            paste_last_hotkey: "Ctrl+Shift+Alt+V".into(),
            workspace_hotkey: "Ctrl+Shift+Alt+O".into(),
            corrections: "OpenFree".into(),
            prompts:
                "Email: Turn this into a short, friendly email with a greeting and a sign-off."
                    .into(),
            appearance: Appearance::System,
            keep_days: 7,
            show_pill: true,
            start_on_login: true,
            models_dir: r"C:\ai\models".into(),
            cleanup_model: r"lmstudio-community\gemma-4-E4B-it-GGUF\gemma-4-E4B-it-Q4_K_M.gguf"
                .into(),
            speech_idle_secs: 60,
            speech_prepared: false,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = data_dir().join("config.json");
        let Ok(json) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&json).unwrap_or_else(|error| {
            // Keep the unreadable file so nothing the user typed is lost.
            log(&format!("config.json could not be read: {error}"));
            _ = std::fs::copy(&path, path.with_extension("broken.json"));
            Self::default()
        })
    }

    pub fn save(&self) -> Result<()> {
        write_whole(
            &data_dir().join("config.json"),
            serde_json::to_string_pretty(self)?.as_bytes(),
        )
    }
}

/// True when a test points the app at a throwaway folder.
pub fn is_test_run() -> bool {
    std::env::var_os("OPENFREE_DATA_DIR").is_some()
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("OPENFREE_DATA_DIR").map_or_else(
        || PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("OpenFree"),
        PathBuf::from,
    )
}

/// Writes beside the file, then swaps it in, so a crash never leaves half a file.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("tmp");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)?;
    Ok(())
}

/// Appends to `openfree.log`. Never pass dictated text here.
pub fn log(message: &str) {
    use std::io::Write;
    let path = data_dir().join("openfree.log");
    _ = std::fs::create_dir_all(data_dir());
    if std::fs::metadata(&path).is_ok_and(|file| file.len() > 1_000_000) {
        _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        _ = writeln!(
            file,
            "{} {message}",
            jiff::Zoned::now().strftime("%F %T%.3f")
        );
    }
}
