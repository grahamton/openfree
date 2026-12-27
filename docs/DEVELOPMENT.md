# Development

## Build

Needs Rust, PowerShell 7 and, for the installer, [NSIS](https://nsis.sourceforge.io). The engine is a pinned build of [llama.cpp](https://github.com/ggml-org/llama.cpp), which the first command downloads and checks.

```powershell
pwsh scripts/get-engine.ps1        # once, after cloning
cargo build --release
makensis installer\openfree.nsi    # writes dist\OpenFree-setup.exe
```

## Release

1. Change the version in `Cargo.toml` and `installer\openfree.nsi`.
2. Build, run every test below, then build the installer.
3. Commit, tag it `v` plus the version, and attach `dist\OpenFree-setup.exe` to a GitHub release.

## Test

```powershell
cargo test --release
cargo test --release -- --ignored --nocapture        # the real microphone
pwsh tests/workspace.ps1 -Models                     # clicks through the window
pwsh tests/titlebar.ps1                              # tabs and dragging, with the real pointer
pwsh -STA tests/drive.ps1 -Wav voice.wav -Silence silence.wav   # hotkeys, pasting, unloading
pwsh -STA tests/apps.ps1 -Wav voice.wav              # Edge or Chrome, Windows Terminal, Notepad
```

The scripts run the real exe on throwaway data. WAV files must be 16 kHz, mono, 16-bit. `apps.ps1` expects the words "OpenFree board"; change that with `-Expect`. Quit OpenFree before `drive.ps1` and `apps.ps1`.

## Design

[design/README.md](../design/README.md) lists every element of the interface with pictures, sizes and colors, and has a column for changes.

The icon is drawn in `assets/icon.svg`, and `assets/icon-small.svg` for 16 to 32 pixels. `assets/icon.ico` holds both, from 16 to 256 pixels. The window shows `assets/logo-small.png` (40 pixels, from the small one) and `assets/logo.png` (128 pixels), so export those again after a change. Colors are in `assets/theme.json`.

## Test hooks

| Variable | Effect |
| --- | --- |
| `OPENFREE_DATA_DIR` | Keeps settings and the log in another folder, and leaves start on login alone |
| `OPENFREE_AUDIO_FILE` | Uses a WAV file instead of the microphone |
