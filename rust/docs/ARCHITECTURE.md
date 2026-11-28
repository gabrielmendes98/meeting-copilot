# Architecture of the Rust port

The Rust port reflects the Electron app in `../src` and `../native`. Behaviour comes from those files: exact strings, limits and edge cases are ported, not reinvented. When the original is macOS-specific, the Windows equivalent is chosen and noted under "Deliberate differences" in `docs/PARITY.md`.

```
crates/core      copilot-core       configuration, settings, history, modes, context library, text, layout (no network, no OS calls beyond files)
crates/ai        copilot-ai         prompts, request builders, OpenAI streaming provider, cloud transcription, audio pipeline, meeting notes
crates/platform  copilot-platform   Windows services: audio devices, screen capture, hotkeys, secrets, window control, autostart, single instance, tray, permissions
crates/mock      copilot-mock       local OpenAI/Groq mock server (also runs in Docker)
crates/app       meeting-copilot    the GPUI application: workspace window, overlay, region selector, controller
```

Dependency direction: `app -> {ai, platform} -> core`. `core` depends on nothing in the workspace. Shared types live in `copilot_core::types` (`Env`, `Platform`, `AudioSource`, `CaptureDevice`, `AudioFrame`, `SecretStore`, `MemorySecretStore`, `Rect`) and are owned by the integrator.

Errors cross crate boundaries as `String` messages that match the original's user-facing text, because the UI shows them verbatim (the Electron renderer showed `error.message`).

## copilot-core

| Module | Ports | Public API (names are binding; add helpers freely) |
| --- | --- | --- |
| `text` | `boundedText` in `src/meeting-history.ts` | `bounded_text(input: Option<&str>, max: usize, label: &str, optional: bool) -> Result<String, String>`; length counts UTF-16 code units like JS `.length` |
| `layout` | `src/overlay-layout.ts` | `constrain_overlay(bounds: Rect, work_area: Rect) -> Rect` |
| `paths` | `app.getPath("userData")` | `app_data_dir() -> PathBuf` (`%APPDATA%\Meeting Copilot`, created on demand); every store also takes an explicit directory for tests |
| `settings` | `src/settings-config.ts`, `src/settings.ts` | ordered `SETTING_DEFAULTS: &[(&str, &str)]`, `SECRET_KEYS`, `SHORTCUT_KEYS`, `LEGACY_SHORTCUT_DEFAULTS`, ordered `MEETING_LANGUAGES: &[(&str, &str)]`, `output_language(env) -> &'static str`, `normalize_shortcut(value, Platform) -> String`, `validate_settings(input: &serde_json::Value) -> Result<Env, String>`, `SettingsStore { dir, secrets: Arc<dyn SecretStore> }` with `load(&self, env: &mut Env) -> Result<(), String>`, `save(&self, input: &Env, env: &mut Env) -> Result<(), String>`, `public_settings(env) -> PublicSettings` (serde, same JSON shape as the original) |
| `config` | `src/providers/config.ts`, `src/transcription/config.ts`, `src/env.ts` | `AgentConfig`, `read_agent_config(&Env) -> Result<AgentConfig, String>`, `missing_agent_keys`, `TranscriptionConfig`, `pick_transcription_provider`, `read_transcription_config`, `missing_transcription_keys`, `missing_keys`, `load_dotenv(paths: &[PathBuf], env: &mut Env)` (no override); base URL overrides from `COPILOT_OPENAI_BASE_URL` and `COPILOT_GROQ_BASE_URL` |
| `history` | `src/meeting-history.ts` | `Meeting`, `MeetingListItem` (serde camelCase like the original JSON), `MeetingHistory::new(dir)` with `add(started_at_ms, transcript)`, `get`, `edit`, `delete`, `list(query)`, `markdown`; files are the original JSON format |
| `modes` | `src/meeting-modes.ts` | `MeetingMode`, `BUILT_IN_MODES` (instructions verbatim), `MeetingModes::new(file)` with `load`, `list() -> ModeList`, `active()`, `choose`, `save`, `remove` |
| `context` | `src/context-files.ts`, `src/context-extraction.ts` | `ContextLibrary::new(dir)` with `list`, `add_paths(&[PathBuf])`, `remove(id)`, `text()`, `save_text`, `agent_context(reference_ids: Option<&[String]>) -> Result<String, String>`; `extract_text(path) -> Result<String, String>` for PDF, DOCX, PPTX and UTF-8 text/code |

## copilot-ai

| Module | Ports | Public API |
| --- | --- | --- |
| `prompts` | constants in `src/agent.ts` | `CONTEXT_RULES`, `CODING_RESPONSE_RULES`, `SCREENSHOT_PROMPT`, `FULL_SCREENSHOT_PROMPT` verbatim |
| `request` | `askFromScreenshot`, `askFromFullScreenshot`, `askWithContext` | `AgentRequest { instructions, text: Option<String>, images: Vec<ImageInput> }`, `ImageInput { base64, mime }`, `ChatTurn { question, answer }`, `screenshot_request(png, reference_context, mode_instructions)`, `full_screenshot_request(..)`, `AskInput` + `ask_with_context_request(&AskInput) -> AgentRequest` (payload JSON byte-identical to `JSON.stringify` in the original, key order and omission of undefined fields included) |
| `openai` | `src/providers/openai.ts` | `OpenAiProvider::new(api_key, model, base_url)`, `async fn answer(&self, req: &AgentRequest, on_text: impl FnMut(&str) + Send, cancel: CancellationToken) -> Result<String, String>`; streamed Chat Completions, `reasoning_effort` table, 60 s timeout, one retry like `maxRetries: 1`, identical error messages |
| `stt` | `src/transcription/cloud.ts` | `CloudTranscriber::new(TranscriptionConfig, language)`, `async fn transcribe(&self, wav: Vec<u8>, file_name: &str, prompt: Option<&str>, allow_empty: bool, cancel) -> Result<String, String>` |
| `audio` | `src/wav.ts`, mixing in `native/audio-capture/main.swift` | `TARGET_RATE = 16_000`; `Mixer` (frames from both devices onto one wall-clock timeline, half gain each when both, mono i16 at 16 kHz); `Chunker` (cut at the quietest 50 ms window between 6 s and 10 s, `flush()` cuts at once); `wav_bytes(&[i16], rate, channels) -> Vec<u8>`; `wav_has_audio(&[u8]) -> bool`, `assert_wav_has_audio(&[u8]) -> Result<(), String>` with the original thresholds |
| `live` | `src/live-session.ts` | `LiveSession` driven by an `AudioFrame` receiver and a `Transcribe` trait: ordered one-at-a-time transcription, transcript accumulation (`segment` joined with a space), `flush_and_transcript().await` (cut now, wait for that chunk), `stop()`, callbacks or a channel for transcript updates and unexpected errors |
| `notes` | `generateMeetingNotes` | `meeting_notes(provider, transcript, language) -> Result<String, String>`: 60,000-character sections, then a combining request |

## copilot-platform (Windows; other targets return "not supported yet" errors)

| Module | Public API |
| --- | --- |
| `audio` | `start_capture(source: AudioSource, tx: std::sync::mpsc::Sender<AudioFrame>) -> Result<CaptureHandle, String>`; WASAPI loopback of the default render device for `System`, default input for `Microphone`; one shared clock for `AudioFrame::at`; `CaptureHandle::stop()` and drop stops |
| `screen` | `primary_display_png() -> Result<Vec<u8>, String>`, `display_png_scaled(display_index, max_side: u32)`, `capture_all_rgba() -> Result<ScreenImage, String>` for the region selector, `crop_png(&ScreenImage, Rect)` |
| `hotkeys` | `parse_accelerator(&str) -> Result<HotKey, String>` for Electron accelerators (`CommandOrControl`, `Alt`, `Option`, `Shift`, `Super`, `\`, `,`, `=`, `-`, arrows, `Space`, `Enter`, F-keys, letters, digits); `Hotkeys` wrapper: `register(name, accelerator) -> Result<(), String>`, `unregister(name)`, `unregister_all()`, `poll() -> Vec<(String, Pressed)>` |
| `secrets` | `KeyringSecretStore` implementing `SecretStore` with the Windows Credential Manager, service `Meeting Copilot` |
| `window` | Win32 on a raw `isize` HWND: `hide`, `show_no_activate`, `set_bounds(Rect)`, `bounds`, `set_topmost`, `set_click_through(bool)`, `set_exclude_from_capture(bool)` (`WDA_EXCLUDEFROMCAPTURE`), `set_tool_window(bool)` (no taskbar / Alt+Tab), `set_no_activate(bool)`, `cursor_position()`, `foreground()`, `work_area_for(Rect)`, `focus(hwnd)` |
| `autostart` | `set_auto_launch(enabled, exe_path)` and `is_auto_launch()` (HKCU Run key) |
| `single_instance` | `acquire(name) -> Result<Instance, AlreadyRunning>`; `AlreadyRunning::signal()` asks the first instance to open its workspace; `Instance::poll_signals()` |
| `tray` | `Tray::new(icon_png, menu items) -> Result<Tray, String>`, menu events as ids, `set_tooltip`, `set_title`, `set_enabled(id, bool)` |
| `permissions` | Windows privacy status for microphone (`CapabilityAccessManager\ConsentStore\microphone`), `open_privacy_settings(kind)` |

## copilot-mock

`copilot-mock` listens on `0.0.0.0:${PORT:-8787}` and serves `POST /v1/chat/completions` (streamed SSE and non-streamed), `POST /v1/audio/transcriptions` and `POST /openai/v1/audio/transcriptions` (multipart), `GET /health`, and `GET /__requests` (the last 50 requests as JSON, for end-to-end checks). Responses are deterministic. `rust/docker/` holds the Dockerfile and compose file; `docker compose -f rust/docker/compose.yml up` starts it. The app reaches it through `COPILOT_OPENAI_BASE_URL=http://127.0.0.1:8787/v1` and `COPILOT_GROQ_BASE_URL=http://127.0.0.1:8787/openai/v1`.

## Rules for every crate

- Port exact user-facing strings, limits and edge cases; cite the original as `src/<file>.ts:<line>` in doc comments where behaviour is non-obvious.
- Every behaviour asserted in `../tests/*.test.cjs` for code in your crate becomes a Rust test.
- `cargo test -p <crate>` and `cargo clippy -p <crate>` pass with no warnings.
