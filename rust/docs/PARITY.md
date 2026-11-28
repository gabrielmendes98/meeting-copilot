# Parity with the Electron app

How each part of the original is reproduced, how it was checked, and where the port differs on purpose. "Verified" means a command ran and passed on 2026-11-28 on Windows 10 (19045).

## Checks that ran

| Check | Result |
| --- | --- |
| `cargo test --workspace` | 193 tests passed (core 47, ai 73, platform 28, mock 41, app 4) before the replay suite was added |
| Parity replay (`crates/*/tests/parity_replay.rs`) over `parity/fixtures` | see the replay report below |
| Platform probes (`cargo run -p copilot-platform --example probe_*`) | 8/8 PASS: loopback 440 Hz peak 0.201, screen, hotkey, secrets, window (31 checks), single instance, autostart, tray |
| `cook/tools/flows.py` against the Docker mock | 40/40 checks passed |
| `cook/tools/e2e.py` (real hotkeys, audio played through the speakers) | session → 6.1 s 16 kHz chunks with `prompt` hint → streamed answer in the overlay → notes on end |
| Reference stills (`cook/refs` vs `cook/stills`) | 10 shots, luma similarity 98.6–99.7 %; critic scores in `cook/ROUNDS.md` |

## Map

| Original | Rust | Checked by |
| --- | --- | --- |
| `src/settings-config.ts`, `src/settings.ts` | `copilot-core::settings` | core tests, replay `validate_settings`, `normalize_shortcut`, `settings_store` |
| `src/providers/*`, `src/transcription/config.ts` | `copilot-core::config`, `copilot-ai::openai` | core/ai tests, replay `agent_config`, `transcription_config`, `openai_adapter` |
| `src/agent.ts` | `copilot-ai::{prompts, request, notes}` | ai tests (prompts compared with the TS source), replay `agent_requests` |
| `src/transcription/cloud.ts` | `copilot-ai::stt` | ai tests, replay `cloud_stt`, e2e mock log |
| `src/live-session.ts`, `native/audio-capture` | `copilot-ai::{audio, live}`, `copilot-platform::audio` | ai tests, probe_audio, e2e |
| `src/wav.ts` | `copilot-ai::audio` | ai tests, replay `wav` |
| `src/meeting-history.ts` | `copilot-core::history` | core tests, replay `history`, flows |
| `src/meeting-modes.ts` | `copilot-core::modes` | core tests (byte-compared list), replay `meeting_modes`, flows |
| `src/context-files.ts`, `src/context-extraction.ts` | `copilot-core::context` | core tests with the original fixtures, flows |
| `src/overlay-layout.ts` | `copilot-core::layout`, `app::windows::copilot_layout` | core tests, replay `constrain_overlay`, flows (move) |
| `src/main.ts` | `app::controller`, `app::windows`, `app::tray` | flows, e2e |
| `src/overlay/*` | `app::ui::{overlay, markdown}` | stills R04–R06, Markdown tests ported from `tests/overlay-markdown.test.cjs` |
| `src/application/*` | `app::ui::{workspace, pages, fields, kit}` | stills R01–R03, R07–R10 |
| `screencapture -i` | `app::ui::region` | flows (drag, Esc) |

## Deliberate differences

1. **Windows instead of macOS.** ScreenCaptureKit → WASAPI loopback; `screencapture` → GDI capture with an in-app region selector; `safeStorage` → Windows Credential Manager; Dock/Mission Control → taskbar/Alt+Tab; menu bar → system tray. Labels say Ctrl/Alt/Shift, "this PC", "system tray".
2. **Not ported:** on-device SpeechAnalyzer (Swift-only API; the option says it is not available on Windows), the Cursor provider (Node-only SDK), macOS permission onboarding, macOS packaging.
3. **Audio:** chunks are 16 kHz mono, cut at the quietest point between 6 and 10 s (the original rotated every 8 s at 48 kHz stereo), and each upload carries the end of the previous transcript as `prompt`. With System audio only, buffered audio is sent after 1 s without frames (loopback is silent when nothing plays). WAV error messages mention Windows.
4. **Keys:** API keys are never written to `settings.json`; keys that Electron encrypted into an existing file are ignored and must be entered once.
5. **Shortcuts:** everyday Ctrl combinations are registered globally only while the overlay is visible or one of our windows is in front.
6. **Overlay mode chooser** opens inside the card (a native popup would be clipped by the overlay window). The workspace selects are gpui-kit dropdowns.
7. **Markdown** is rendered by a Rust port of `markdown.js` with the overlay styles; inline code uses Consolas.
8. **Cancellation** of a streamed answer returns "Request was aborted." internally (the UI shows "Response stopped." as before).
9. **PDF** text comes from `pdf-extract`; whitespace can differ from pdf.js.
10. **Errors** from the secret store read "Credential storage is unavailable. Settings were not saved. (…)".

## Known gaps

- A default shortcut held by another app (here: Ctrl+Alt+Space) shows the original's registration error at startup and blocks Settings saves until changed — same as the original, but it can surprise on Windows.
- Not verified here: live OpenAI/Groq calls (no keys; all checks used the mock), macOS (not built), multi-monitor and mixed-DPI placement (one 1920×1080 display at 100 %), microphone capture with real speech (the microphone was silent).
