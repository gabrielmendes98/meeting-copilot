# Transcription spec (provider selection, cloud STT, macOS clip adapter, service)
Sources: `src/transcription/{config,cloud,macos,service,index,errors,types}.ts`, `src/transcribe.ts`, transcription call sites in `src/main.ts`. Capture, chunking and live sessions are in `audio-capture.md`. Fixtures: `rust/parity/fixtures/transcription_config.json` (68 cases), `cloud_stt.json` (28 cases).
Recorded 2026-11-28 from branch rust-app.

Tags: `proven` = code read or recorded fixture case (`fixture <file>#"<name>"`); `inferred`; `unknown`. Nested bullets and numbered steps inherit the tag of the line that introduces them.

## 1. Provider selection

- `pickTranscriptionProvider(env)`: (proven: src/transcription/config.ts:10-19; fixture transcription_config.json#"pickTranscriptionProvider: agent key does not count")
  - `explicit = STT_PROVIDER.trim().toLowerCase() || "auto"`.
  - `macos`, `speech` and `local` give `macos`; `openai` and `groq` give themselves.
  - `auto` gives `openai` when `STT_PROVIDER_API_KEY.trim()` is non-empty, else `macos`. The agent key and legacy `OPENAI_API_KEY`/`GROQ_API_KEY` never count.
- Any other value throws `TranscribeError` with ``Unknown STT_PROVIDER "<lower-cased>". Choose auto, macos, openai, or groq.``. (proven: src/transcription/config.ts:14-16; fixture transcription_config.json#"pickTranscriptionProvider: unknown provider")
- `readTranscriptionConfig(env)`, with keys in this order: (proven: src/transcription/config.ts:21-39)
  - macos: `{provider:"macos", mode:"live"}`.
  - groq: `{provider, mode:"rotating", apiKey, model:"whisper-large-v3-turbo", url:"https://api.groq.com/openai/v1/audio/transcriptions"}`.
  - openai: the same keys with `model:"gpt-4o-mini-transcribe"`, `url:"https://api.openai.com/v1/audio/transcriptions"`.
- The `"clip"` mode exists in the type but no config produces it. `supportsLive` (`mode !== "clip"`) is therefore always true, and the clip-recording path in main.ts (`capture` plus `assertWavHasAudio` plus `transcribeWav`) is unreachable in practice. (proven: src/transcription/config.ts:8,24-38; src/transcription/service.ts:19-21; src/main.ts:729-734)
- `missingTranscriptionKeys(env)` returns `[]` for macos or when a key is set, else `["STT_PROVIDER_API_KEY"]`; it throws for an unknown provider. (proven: src/transcription/config.ts:41-45; fixture transcription_config.json#"missingTranscriptionKeys: groq with whitespace key")
- `createTranscriptionProvider` throws `STT_PROVIDER_API_KEY is not set. See .env.example.` for a keyless cloud config, and otherwise returns `CloudTranscriptionProvider` or `MacosTranscriptionProvider`. (proven: src/transcription/index.ts:5-25; fixture transcription_config.json#"createTranscriptionProvider: groq no key")
- Windows port: `macos` has no Windows engine. With no STT key, `auto` resolves to `macos`, which cannot work on Windows. The port must choose a behaviour (an error asking for a key, or a local engine) and document it. (inferred: src/transcription/config.ts:17-18 — macOS default)

## 2. Cloud request (`CloudTranscriptionProvider.transcribe(wavPath, allowEmpty = false)`)

1. If disposed, throw `Transcription was cancelled.`. Read the file, then check `disposed` again. (proven: src/transcription/cloud.ts:24-26; fixture cloud_stt.json#"disposed provider cancels before reading")
2. If the file is 44 bytes or fewer, throw `Captured audio is empty.` with no request. A 45-byte file is uploaded. (proven: src/transcription/cloud.ts:27; fixture cloud_stt.json#"empty WAV (44 bytes) never uploads", #"45-byte WAV uploads")
3. Build multipart FormData entries in this order: (proven: src/transcription/cloud.ts:28-32; fixture cloud_stt.json#"openai ok trims text")
   - `file`: a Blob of type `audio/wav`, named after the basename of the path;
   - `model`;
   - `language`: `(MEETING_AUDIO_LANGUAGE || "en-US").split("-")[0]`, so `pt-BR` gives `pt`, `""` gives `en`, `xx-YY` gives `xx`, unvalidated;
   - `response_format`: `json`.
4. Send `POST config.url` with the header `Authorization: Bearer <key>` (fetch sets the multipart content type). A 60 s timer aborts the request. (proven: src/transcription/cloud.ts:34-43; fixture cloud_stt.json#"groq ok")
5. A non-2xx response throws ``STT failed (<status>): <body.slice(0, 400)>``, even with `allowEmpty`. (proven: src/transcription/cloud.ts:44-47; fixture cloud_stt.json#"HTTP 500 body cut to 400 characters", #"HTTP 429 even with allowEmpty")
6. Otherwise parse the body as JSON. `text` is `json.text.trim()` when `json.text` is a string, else `""`. An empty `text` throws `Transcription came back empty.` unless `allowEmpty`, in which case `""` is returned. (proven: src/transcription/cloud.ts:48-52; fixture cloud_stt.json#"JSON null allowed when allowEmpty")
7. Any other throw becomes `Transcription was cancelled or timed out.` when aborted, else ``Transcription failed: <message or String(value)>``. A non-JSON body gives `Transcription failed: Unexpected token 'b', "bad json" is not valid JSON` (V8 text, engine-dependent). (proven: src/transcription/cloud.ts:53-57; fixture cloud_stt.json#"non-JSON body", #"non-Error thrown")

- All errors are `TranscribeError` (`name = "TranscribeError"`). (proven: src/transcription/errors.ts:1-6)
- `dispose()` sets `disposed`, aborts every in-flight upload (which then reports `…cancelled or timed out.`), and stops the live session. (proven: src/transcription/cloud.ts:64-70; tests/transcription.test.cjs:108-124)
- Live use: `createLiveSession()` returns one cached `RotatingLiveSession` whose chunk transcriber is `transcribe(file, true)`, so empty chunks are allowed. (proven: src/transcription/cloud.ts:19-21)
- The language is read from `process.env` at request time; there is no per-provider prompt parameter. ARCHITECTURE.md's `prompt: Option<&str>` has no original counterpart. (proven: src/transcription/cloud.ts:31; inferred: rust/docs/ARCHITECTURE.md stt row — port addition)

## 3. macOS clip adapter (not ported; documented for parity notes)

- Runs `open -W -n -a "<Meeting Copilot Speech.app>" --args <wav> <wav>.stt.json [--locale <MEETING_AUDIO_LANGUAGE>]`; `--locale` is added only when the locale is set and is not `en-US`. (proven: src/transcription/macos.ts:37-42)
- It reads `{ok, text, error}` from the output file. Success needs `ok && text.trim()`. Otherwise the error is the helper's `error`, or `SpeechAnalyzer failed. Allow Meeting Copilot Speech in System Settings → Privacy → Speech Recognition.`. When no output exists, it is stderr, or `open exited with code <n>`, or `Could not start macOS speech recognition.`. (proven: src/transcription/macos.ts:72-88)
- Timeout after 180 s: `Timed out waiting for SpeechAnalyzer. The first run may download an on-device English model; if a permission dialog appeared, allow Meeting Copilot Speech.`. Cancellation gives `Transcription was cancelled.`. A missing helper gives `Speech app not found. Run npm run build in the project.`. (proven: src/transcription/macos.ts:55-64; src/native-bin.ts:24-26)

## 4. `TranscriptionService` and facade

- Creates the provider lazily, once, from `readTranscriptionConfig()` at first use. A creation failure clears the cache so the next call retries. (proven: src/transcription/service.ts:27-39; tests/transcription.test.cjs)
- `transcribe(path)` forwards to the provider. (proven: src/transcription/service.ts:45-61)
- `start()` throws `The selected transcription provider does not support live listening.` when the provider has no `createLiveSession`. Otherwise it caches the live session, wires `onUnexpectedExit` and `onTranscript` through, and awaits `live.start()`. (proven: src/transcription/service.ts:45-61)
- `flushAndTranscript()` throws `Not listening.` when no live session exists. `stop()` stops the live session but keeps the provider. (proven: src/transcription/service.ts:63-71)
- After `dispose()`, everything rejects with `The transcription service has been disposed.`. `dispose()` invokes an initialized provider's `dispose` immediately (so native stop commands are written before exit) and awaits a pending creation. (proven: src/transcription/service.ts:28,41-43,73-85)
- `resetTranscription()` disposes the service and creates a new one, carrying over both callbacks. It runs after every settings save. (proven: src/transcribe.ts:10-17; src/main.ts:482)
- main.ts wiring: (proven: src/main.ts:1060-1068)
  - `onTranscript(text)` calls `updateTranscript(text)` with the **whole accumulated** transcript; the live session joins chunk texts with a single space, skipping empty ones (src/live-session.ts:329-330).
  - `onUnexpectedExit(err)` saves `pausedTranscript`, refreshes the tray, and shows the overlay error `err.message`.
- Before each chat, when transcription is active, `updateTranscript(await transcription.flushAndTranscript())` runs, so the agent sees audio up to the moment of asking. (proven: src/main.ts:904)

## 5. Quirks

- `STT_PROVIDER` aliases (`speech`, `local`) and case are accepted by the config reader but rejected by `validateSettings`, so they can only come from `.env`. (proven: src/transcription/config.ts:11-12; src/settings-config.ts:63)
- The language field drops the region (`zh-CN` becomes `zh`), and `en-US` is the fallback even for STT providers that would auto-detect. (proven: fixture cloud_stt.json#"language from MEETING_AUDIO_LANGUAGE=\"zh-CN\"")
- HTTP error bodies (up to 400 characters, possibly JSON) are shown to the user verbatim. (proven: fixture cloud_stt.json#"HTTP 413 JSON body")
