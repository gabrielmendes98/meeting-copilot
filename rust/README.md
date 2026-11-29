# Meeting Copilot (Rust + GPUI)

A pure-Rust port of the Electron Meeting Copilot in `../src`. Press a hotkey to transcribe the meeting's audio, ask AI about the conversation or your screen, and read the answer in a floating overlay. Windows first; the UI is GPUI (`gpui-kit` 0.11).

## Build and run

Requirements: Windows 10/11, Rust 1.99+ with the MSVC toolchain.

```powershell
cd rust
cargo run -p meeting-copilot --release
```

Configuration comes from a `.env` file in the working directory or next to the executable (same keys as the original, see `../.env.example`), overridden by what you save in Settings. API keys saved in Settings are stored in Windows Credential Manager under "Meeting Copilot".

| Key | Meaning |
| --- | --- |
| `AGENT_PROVIDER` | `openai` (Cursor is not available in the Rust version) |
| `AGENT_MODEL` | e.g. `gpt-4.1-mini`, `gpt-6.2-sol`, or its paid tiers `gpt-6.2-sol-fast` and `gpt-6.2-sol-ultrafast` |
| `AGENT_API_KEY` | OpenAI key |
| `STT_PROVIDER` | `openai` or `groq` (on-device speech is not available on Windows) |
| `STT_PROVIDER_API_KEY` | key for the transcription service |
| `AUTO_ANSWER` | `on` answers interview questions about 1.2 s after the speaker stops (System audio, in an interview template or a custom mode) |
| `COPILOT_OPENAI_BASE_URL`, `COPILOT_GROQ_BASE_URL` | point the app at another endpoint, such as the mock below |

## Run against the local mock (no API keys)

```powershell
docker compose -f rust/docker/compose.yml up -d --build
$env:COPILOT_OPENAI_BASE_URL = "http://127.0.0.1:8787/v1"
$env:COPILOT_GROQ_BASE_URL = "http://127.0.0.1:8787/openai/v1"
$env:AGENT_API_KEY = "mock"; $env:STT_PROVIDER = "openai"; $env:STT_PROVIDER_API_KEY = "mock"
cargo run -p meeting-copilot
```

Without Docker: `cargo run -p copilot-mock` (listens on 127.0.0.1:8787). See `docker/README.md` for the mock's control headers.

## Default shortcuts (Windows)

| Action | Shortcut |
| --- | --- |
| Start or end session | Ctrl+Shift+\ |
| Show or hide overlay | Ctrl+\ |
| Ask about screen or audio | Ctrl+Enter |
| Improve the previous solution (also in stealth) | Alt+Shift+I |
| New chat | Ctrl+R |
| Settings | Ctrl+, |
| Region / full screenshot | Alt+Shift+Space / Alt+Ctrl+Space |
| Stealth / restore | Alt+Shift+S |
| Move overlay | Ctrl+Arrows |
| Scroll reply | Ctrl+Shift+Up/Down |
| Opacity / reset | Alt+Shift+- / Alt+Shift+= / Alt+Shift+0 |

Ctrl+Enter, Ctrl+R, Ctrl+comma, Ctrl+Arrows and Ctrl+Shift+Up/Down are registered system-wide only while the overlay is visible or a Meeting Copilot window is in front, so they don't break other apps. If another app already holds a shortcut, the app says so and Settings will not save until you choose a different one.

## Workspace layout

```
crates/core      copilot-core       settings, config, history, modes, context library (PDF/DOCX/PPTX/text)
crates/ai        copilot-ai         prompts, OpenAI streaming, cloud transcription, audio mixer/chunker, live session, notes
crates/platform  copilot-platform   WASAPI loopback + microphone, screen capture, hotkeys, Credential Manager, window control, tray, autostart, single instance
crates/mock      copilot-mock       OpenAI/Groq mock server (also in Docker)
crates/app       meeting-copilot    the GPUI app: workspace window, overlay, region selector, controller
parity/          recordings of the original TypeScript's behaviour (1,184 cases) used by replay tests
docs/            ARCHITECTURE.md, PARITY.md, spec/ (evidence spec with file:line citations)
```

The landing page that presents this app is in [`../site`](../site/README.md). Its build reads the shortcut defaults, mode names and button labels from these crates and fails when the page says something else.

## Tests

```powershell
cargo test --workspace
```

Overlay checks (Esc, handle drag, Ctrl+Enter, context errors) run on a hidden Windows desktop, so nothing appears on screen. They start their own mock and need Python and a build:

```powershell
python e2e/hidden_desktop.py target/debug/meeting-copilot.exe target/debug/copilot-mock.exe $env:TEMP/copilot-e2e
```

Other end-to-end checks (need the mock running) live outside the repo's product code in `../cook/tools/`: `flows.py` drives every flow through a test-only automation hook (`COPILOT_AUTOMATION`, `COPILOT_DATA_DIR`), and `e2e.py` uses real hotkeys and loopback audio.

## Data

`%APPDATA%\Meeting Copilot`: `settings.json`, `meetings\*.json`, `meeting-modes.json`, `context-files.json`, `context-text.json` — the same formats as the Electron app (API keys excepted).
