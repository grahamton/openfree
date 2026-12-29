<div align="center">

<img src="assets/icon.svg" width="96" alt="">

# OpenFree

**Dictation at your cursor, in any Windows app. Private, fast and free.**

[![Latest release](https://img.shields.io/github/v/release/grahamton/openfree?label=release&color=F26430)](https://github.com/grahamton/openfree/releases/latest)
![Windows](https://img.shields.io/badge/Windows-11-2A1710)
![Built with Rust](https://img.shields.io/badge/built%20with-Rust-2A1710)

[Download](https://github.com/grahamton/openfree/releases/latest) · [Set up](#set-up) · [Use it](#use-it) · [Build it](docs/DEVELOPMENT.md)

</div>

Hold `Ctrl+Shift+Space`, talk, and let go. Your words appear where you were typing, punctuated and without the "um"s. It works in browsers, terminals, editors and anything else that accepts a paste.

Your voice never leaves your computer. There is no account, no subscription and no server.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="design/screens/window-dark.png">
  <img src="design/screens/window-light.png" alt="The OpenFree window: a list of recent dictations on the left, and the chosen one open for editing on the right, with cleanup buttons below it">
</picture>

## Why OpenFree

- **It is quick.** Once the model is loaded, 28 seconds of speech becomes text in about 0.3 seconds on a laptop RTX 5060.
- **It doesn't lose your words.** Every dictation is kept in a log and copied to the clipboard. If there is nowhere to paste, press `Ctrl+V` when you are ready.
- **It stays out of the way.** A small pill shows what is happening and never takes your cursor. Turn it off, and the tray icon still shows it.
- **It stays quiet.** Models load when you need them and leave memory afterwards, so they don't keep your fans running.
- **It learns your names.** List the names and jargon you use, and OpenFree fixes them every time.

## Set up

You need Windows, a microphone and a graphics card that supports Vulkan. OpenFree has been tested on one Windows 11 laptop with an NVIDIA card. Other hardware should work, but more slowly.

**1. Install the app.** Download `OpenFree-setup.exe` from the [latest release](https://github.com/grahamton/openfree/releases/latest) and run it. It needs no administrator rights. The installer isn't signed, so Windows may show a SmartScreen warning.

**2. Get the speech model** (about 470 MB). Run this in PowerShell:

```powershell
$speech = "C:\ai\models\ggml-org\cohere-transcribe-2.0-nano-GGUF"
$from = "https://huggingface.co/ggml-org/cohere-transcribe-2.0-nano-GGUF/resolve/main"
mkdir $speech -Force
curl.exe -L "$from/cohere-transcribe-2.0-nano-Q8_0.gguf" -o "$speech\cohere-transcribe-2.0-nano-Q8_0.gguf"
curl.exe -L "$from/mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf" -o "$speech\mmproj-cohere-transcribe-2.0-nano-Q8_0.gguf"
```

**3. Get the cleanup model, if you want it** (5.3 GB). Dictation works without it. Only the Clean, Polished and custom cleanup levels need it.

```powershell
$cleanup = "C:\ai\models\lmstudio-community\gemma-4-E4B-it-GGUF"
mkdir $cleanup -Force
curl.exe -L "https://huggingface.co/lmstudio-community/gemma-4-E4B-it-GGUF/resolve/main/gemma-4-E4B-it-Q4_K_M.gguf" -o "$cleanup\gemma-4-E4B-it-Q4_K_M.gguf"
```

**4. Restart OpenFree, then talk.** The first start prepares the speech model, which takes about 10 seconds.

To keep models somewhere else, change `models_dir` in `%APPDATA%\OpenFree\config.json`.

## Use it

| Press | To |
| --- | --- |
| `Ctrl+Shift+Space`, held | Dictate until you let go |
| `Ctrl+Shift+Alt+Space` | Start dictating, then press again to stop |
| `Ctrl+Shift+Alt+V` | Paste the last dictation again |
| `Ctrl+Shift+Alt+O` | Open OpenFree |

You can change all four in Settings. OpenFree lives in the notification area, next to the clock.

<div align="center">
<img src="design/screens/pill-states.png" width="620" alt="The pill in each state, in dark and light: Listening, Writing, Pasted, Copied, Nothing heard, and a problem message">
</div>

### Clean up what you said

Open a dictation and pick a level. The original is always kept, and you can undo.

| Level | What it does | Takes |
| --- | --- | --- |
| Raw | Shows what was heard, with your corrections and numbers as digits | No time |
| Light | Drops fillers and repeated words | No time |
| Clean | Fixes grammar and false starts. "Tuesday, no wait, Wednesday" becomes "Wednesday" | About 5 seconds |
| Polished | Rewrites for clarity | About 5 seconds |
| Your own | Follows a prompt you write in Settings, such as `Email: Turn this into a short, friendly email.` | About 5 seconds |

Name your own prompt `Clean:` or `Polished:` to replace that level. If a line cannot be used, Settings says why.

### Teach it your words

In Settings, under Corrections, put one name on each line. OpenFree fixes its spacing and capitals, so `OpenFree` also repairs "open free". If a name is heard as something else entirely, add that after a colon:

```text
OpenFree
kubectl: cube cuddle, cube control
```

### Numbers

Spoken times, versions and numbers from 10 up are written as digits: "eleven twenty two p.m." becomes "11:22 p.m.", and "two point one point oh" becomes "2.1.0". Small numbers stay words, as in "two apps", and so does anything unclear.

## Privacy

- Speech and cleanup run on your computer. OpenFree sends nothing over the internet.
- Sound is never saved. Text is kept for 7 days, or for as long as you choose, and pinned dictations stay until you delete them.
- Settings and the log are plain files in `%APPDATA%\OpenFree`. They are not encrypted. Uninstalling leaves them there, so delete that folder to remove everything.
- Each dictation also goes on the Windows clipboard, so clipboard history can keep a copy.

## Good to know

- **It says there is no sound from the microphone.** The microphone is probably muted in Windows.
- **It says "Copied, press Ctrl+V".** There was nowhere to paste, or the app in front runs as administrator, which Windows doesn't let other apps type into.
- **A hotkey does nothing.** Another app may be using it. Settings says so, and you can pick another.
- **It only expects English** for now.
- **Recordings over 30 seconds** are split at a pause. Text near a split is sometimes formatted differently, such as "3 30" instead of "3:30".

## How it works

```mermaid
flowchart LR
    A[Hotkey] --> B[Record] --> C[Speech model] --> D[Your corrections] --> E[Paste at cursor]
    D --> F[Clipboard and log] -. when you ask .-> G[Cleanup model]
```

OpenFree is a small Rust app with a native interface made with [GPUI Kit](https://gpui-kit.com). It runs its models with a bundled copy of [llama.cpp](https://github.com/ggml-org/llama.cpp): [Cohere Transcribe 2 Nano](https://huggingface.co/CohereLabs/cohere-transcribe-2.0-nano) for speech and [Gemma 4 E4B](https://huggingface.co/google/gemma-4-E4B-it) for cleanup.

## More

- [Development guide](docs/DEVELOPMENT.md): build, test and release
- [Design spec](design/README.md): every element of the interface
- [Roadmap](ROADMAP.md): what comes next

## License

[MIT](LICENSE). The bundled llama.cpp is also MIT. The models are downloaded separately and have their own licenses.
