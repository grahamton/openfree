//! The models, run by the bundled llama.cpp as a child process on this
//! computer. A model is in memory only while its `Model` value exists.

use crate::config::{Config, log};
use anyhow::{Context as _, Result, bail};
use base64::Engine as _;
use serde_json::{Value, json};
use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct Model {
    child: Child,
    port: u16,
    key: String,
    ready: bool,
}

impl Drop for Model {
    fn drop(&mut self) {
        _ = self.child.kill();
        _ = self.child.wait();
    }
}

impl Model {
    /// Starts loading and returns at once, so it can load while the user talks.
    pub fn speech(config: &Config) -> Result<Self> {
        let [model, encoder] = speech_files(config);
        Self::load(&model, |command| {
            command.arg("--mmproj").arg(encoder);
        })
    }

    pub fn cleanup(config: &Config) -> Result<Self> {
        Self::load(&config.models_dir.join(&config.cleanup_model), |command| {
            command.args(["-c", "8192"]);
        })
    }

    fn load(model: &Path, more: impl FnOnce(&mut Command)) -> Result<Self> {
        if !model.is_file() {
            bail!("Model not found: {}", model.display());
        }
        // Ask Windows for a free port, then hand it over.
        let port = std::net::TcpListener::bind("127.0.0.1:0")?
            .local_addr()?
            .port();
        let key = uuid::Uuid::new_v4().to_string();
        let device = device();
        let mut command = engine();
        command
            .arg("-m")
            .arg(model)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["-np", "1", "--poll", "0", "--no-webui", "--device", device])
            .env("LLAMA_API_KEY", &key)
            .env("MTMD_BACKEND_DEVICE", device);
        more(&mut command);
        let child = command
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("The speech engine is missing")?;
        Ok(Self {
            child,
            port,
            key,
            ready: false,
        })
    }

    fn wait_until_ready(&mut self) -> Result<()> {
        let started = Instant::now();
        while !self.ready {
            if let Some(status) = self.child.try_wait()? {
                bail!("The model stopped while loading ({status})");
            }
            if started.elapsed() > Duration::from_secs(90) {
                bail!("The model took too long to load");
            }
            self.ready = ureq::get(format!("http://127.0.0.1:{}/health", self.port))
                .config()
                .timeout_global(Some(Duration::from_secs(2)))
                .build()
                .call()
                .is_ok();
            if !self.ready {
                std::thread::sleep(Duration::from_millis(40));
            }
        }
        Ok(())
    }

    fn chat(&mut self, messages: Value) -> Result<String> {
        self.wait_until_ready()?;
        let mut reply = ureq::post(format!(
            "http://127.0.0.1:{}/v1/chat/completions",
            self.port
        ))
        .config()
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .header("Authorization", format!("Bearer {}", self.key))
        .send_json(json!({
            "temperature": 0,
            "messages": messages,
            "chat_template_kwargs": { "enable_thinking": false },
        }))?;
        let reply: Value = reply.body_mut().read_json()?;
        reply["choices"][0]["message"]["content"]
            .as_str()
            .map(|text| text.trim().to_string())
            .context("The model gave no answer")
    }

    /// `wav` is 16 kHz mono and at most about 30 seconds long.
    pub fn transcribe(&mut self, wav: &[u8]) -> Result<String> {
        self.chat(json!([
            { "role": "system", "content": "<|clean|><|en|>" },
            { "role": "user", "content": [{
                "type": "input_audio",
                "input_audio": {
                    "data": base64::engine::general_purpose::STANDARD.encode(wav),
                    "format": "wav",
                },
            }]},
        ]))
    }

    pub fn rewrite(&mut self, instruction: &str, text: &str) -> Result<String> {
        self.chat(json!([
            { "role": "system", "content": instruction },
            { "role": "user", "content": text },
        ]))
    }
}

pub fn speech_files(config: &Config) -> [PathBuf; 2] {
    let dir = config
        .models_dir
        .join(r"ggml-org\cohere-transcribe-2.0-nano-GGUF");
    [
        dir.join("cohere-transcribe-2.0-nano-Q8_0.gguf"),
        dir.join("mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf"),
    ]
}

/// The engine sits beside the installed app, or in the repository when the
/// app runs from `target/release`.
fn engine() -> Command {
    let exe = std::env::current_exe().unwrap_or_default();
    let path = exe
        .ancestors()
        .skip(1)
        .take(4)
        .map(|dir| dir.join(r"engine\llama-server.exe"))
        .find(|path| path.is_file())
        .unwrap_or_else(|| r"engine\llama-server.exe".into());
    let mut command = Command::new(path);
    command
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null());
    command
}

/// Prefers the NVIDIA card: in testing it was about twelve times faster than
/// the other processors here, so it does the least work overall.
pub fn device() -> &'static str {
    static DEVICE: OnceLock<String> = OnceLock::new();
    DEVICE.get_or_init(|| {
        let listed = engine()
            .arg("--list-devices")
            .output()
            .map(|output| {
                String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned()
            })
            .unwrap_or_default();
        let device = choose_device(&listed);
        log(&format!("models run on {device}"));
        device
    })
}

fn choose_device(listed: &str) -> String {
    let devices: Vec<(&str, &str)> = listed
        .lines()
        .filter_map(|line| line.trim().split_once(": "))
        .filter(|(id, _)| id.starts_with("Vulkan"))
        .collect();
    devices
        .iter()
        .find(|(_, name)| name.contains("NVIDIA"))
        .or(devices.first())
        .map_or("none", |(id, _)| id)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::choose_device;

    #[test]
    fn the_nvidia_card_is_chosen_wherever_it_is_listed() {
        let both = "Available devices:\n  Vulkan0: Intel(R) Graphics (18347 MiB)\n  \
                    Vulkan1: NVIDIA GeForce RTX 5060 Laptop GPU (7899 MiB)";
        assert_eq!(choose_device(both), "Vulkan1");
        assert_eq!(
            choose_device("  Vulkan0: Intel(R) Graphics (1 MiB)"),
            "Vulkan0"
        );
        assert_eq!(choose_device("Available devices:"), "none");
    }
}
