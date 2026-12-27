# OpenFree

Dictation at your cursor, in any Windows app. Hold a hotkey, talk, let go, and clean text appears where you are typing. Everything runs on your laptop.

## Use

| Shortcut | What it does |
| --- | --- |
| Hold `Ctrl+Shift+Space` | Dictate while held |
| `Ctrl+Shift+Alt+Space` | Start dictating, press again to stop |
| `Ctrl+Shift+Alt+V` | Paste the last dictation again |
| `Ctrl+Shift+Alt+O` | Open OpenFree |

All four can be changed in Settings. OpenFree lives in the notification area; click its icon to open it.

- **Misfires:** every dictation stays on the clipboard and in the log. When there is nowhere to paste, the pill says "Copied, press Ctrl+V".
- **Log:** search, edit, copy, pin and delete. Text only, kept 7 days unless pinned.
- **Cleanup:** Raw and Light are instant. Clean, Polished and your own prompts load a model for a few seconds, only when you click them, and unload it right after. What was heard is always kept.
- **Corrections:** a list of names in Settings. `kubectl: cube cuddle` also fixes a specific mishearing.

## Install

Run `dist\OpenFree-setup.exe`. It needs no administrator rights. The models are separate, under `C:\ai\models` (`models_dir` in the config):

| Model | Use | Size |
| --- | --- | --- |
| [`ggml-org/cohere-transcribe-2.0-nano-GGUF`](https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF), Q8_0 and its mmproj | Speech | about 1 GB in use |
| `lmstudio-community/gemma-4-E4B-it-GGUF`, Q4_K_M | Cleanup | 5 GB |

Settings lists any model file it can't find. Settings and the log are in `%APPDATA%\OpenFree`.

## Build

Needs Rust, PowerShell 7 and, for the installer, [NSIS](https://nsis.sourceforge.io). The engine is a pinned build of [llama.cpp](https://github.com/ggml-org/llama.cpp), which the first command downloads and checks.

```powershell
pwsh scripts/get-engine.ps1        # once, after cloning
cargo build --release
makensis installer\openfree.nsi   # writes dist\OpenFree-setup.exe
```

## Release

1. Change the version in `Cargo.toml` and `installer\openfree.nsi`.
2. Build, run every test below, then build the installer.
3. Commit, and tag it `v` plus the version.

## Test

```powershell
cargo test --release
cargo test --release -- --ignored --nocapture        # the real microphone
pwsh tests/workspace.ps1 -Models                     # clicks through the window
pwsh tests/titlebar.ps1                               # tabs and dragging, with the real pointer
pwsh -STA tests/drive.ps1 -Wav voice.wav -Silence silence.wav   # hotkeys, pasting, unloading
pwsh -STA tests/apps.ps1 -Wav voice.wav              # Edge or Chrome, Windows Terminal, Notepad
```

The scripts run the real exe on throwaway data. WAV files must be 16 kHz, mono, 16-bit. `apps.ps1` expects the words "OpenFree board"; change that with `-Expect`. Quit OpenFree before `drive.ps1` and `apps.ps1`.

## Design

[design/README.md](design/README.md) lists every element of the interface with pictures, sizes and colors, and has a column for changes.

The icon is drawn in `assets/icon.svg`, and `assets/icon-small.svg` for 16 to 24 pixels. `assets/icon.ico` holds both, from 16 to 256 pixels.
