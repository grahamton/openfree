# OpenFree

Windows dictation app: hotkey, record, transcribe locally, paste at the cursor. Rust and GPUI (`gpui-kit`). No server, no web view. README.md covers use, for the public. docs/DEVELOPMENT.md covers build, tests and release.

## Map

| File | Purpose |
| --- | --- |
| `src/main.rs` | Wiring |
| `src/dictation.rs` | The pipeline: a recorder thread and a transcriber thread |
| `src/audio.rs` | Microphone, speech detection, splitting |
| `src/engine.rs` | Runs `engine\llama-server.exe` as a child process, for both models |
| `src/paste.rs` | Clipboard and Ctrl+V |
| `src/text.rs`, `src/numbers.rs`, `src/cleanup.rs` | Corrections and Light; spoken numbers as digits; the model-backed levels |
| `src/history.rs`, `src/config.rs` | `log.json` and `config.json` in `%APPDATA%\OpenFree` |
| `src/session.rs` | State the interface shows and changes |
| `src/look.rs`, `src/terrain.rs` | Theme (`assets/theme.json`), logo, capsule controls; the drawn ridges |
| `src/motion.rs` | The short animations in the main window |
| `src/hotkeys.rs`, `src/tray.rs`, `src/overlay.rs`, `src/workspace.rs`, `src/settings.rs` | Interface |

## Rules

- **Models never idle in memory.** Speech loads on the hotkey and unloads after 60 s. Cleanup loads only on a click and unloads at once. Fan noise is why.
- **The overlay must never take focus**, or the paste lands in the wrong place.
- **Never lose a dictation.** It goes to the log even when pasting fails.
- **Clean speech needs `/v1/chat/completions`** with the system message `<|clean|><|en|>`. `/v1/audio/transcriptions` is always verbatim.
- **The speech model rejects audio over 30 s**, so `audio::split` cuts it. It also invents text on silence, so `has_speech` runs first.
- **Hotkeys and the tray live on the main thread**, whose message loop feeds them.
- Read the gpui-kit skills before changing the interface, and keep `design/README.md` in step with it. Its **Your change** column holds the owner's requests.
- The installer needs the engine in `engine\` (`scripts/get-engine.ps1`). A new engine version means rerunning every test.
- `tests/drive.ps1` and `tests/apps.ps1` press real keys. Run them only when nobody is using the computer.
- This repository is public: no private names, recordings or dictations in code, tests or pictures.
- `OPENFREE_DATA_DIR` moves the data folder and `OPENFREE_AUDIO_FILE` replaces the microphone. Use both in tests, never the real log.

## Why these models

Tested on the owner's voice, December 2026. Cohere Nano beat Whisper base, small and turbo, and takes about 0.3 s for 28 s of speech. Gemma 4 E4B, Qwen3-VL 4B and grug-3b cleaned up equally fast; Gemma followed instructions best and used the least graphics memory.
