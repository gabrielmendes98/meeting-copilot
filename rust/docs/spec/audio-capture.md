# Audio capture, mixing, chunking and live transcription: evidence spec
Source files covered: `native/audio-capture/main.swift`, `native/audio-capture/Info.plist`, `src/live-session.ts`, `src/capture.ts`, `src/wav.ts`, `src/native-bin.ts`, plus the call sites in `src/main.ts` and `src/transcription/{config,service,cloud,macos}.ts`
Recorded 2026-11-28 from branch rust-app

Tags: `proven` means the cited lines do it. `inferred` means it follows from the cited lines for the reason given. `unknown` means the source does not settle it. In prose, `main.swift` means `native/audio-capture/main.swift`.

## 0. Read first: where the brief and ARCHITECTURE.md differ from the source

- The original has no quietest-window or amplitude-based cutter. A fixed one-shot timer cuts each chunk and is re-armed after every cut (proven: native/audio-capture/main.swift:422-433)
- The "quietest 50 ms window between 6 s and 10 s" rule is defined in the Rust design doc (proven: rust/docs/ARCHITECTURE.md:38)
- The word `quiet` appears nowhere under `native/` or `src/` on `rust-app` or `main`, so that rule has no source in the original (inferred: native/audio-capture/main.swift:422-433 — case-insensitive greps of both branches found only the design doc)
- The Rust `Chunker` rule is therefore a deliberate behaviour change and belongs in `docs/PARITY.md` (inferred: rust/docs/ARCHITECTURE.md:3 — differences from the original are recorded there)
- These are not defined anywhere: the quietness metric (RMS, peak or mean-abs), hop and alignment of the 50 ms window, the tie-break, and what happens at 10 s when nothing is quiet (unknown: the integrator has to specify them; ARCHITECTURE.md:38 gives only "50 ms" and "6 s and 10 s")
- Live intervals actually used: 8 s with a cloud transcriber, 5 s with the macOS speech helper (proven: src/live-session.ts:206)
- `TranscriptionService.supportsLive` is `mode !== "clip"` (proven: src/transcription/service.ts:19-21)
- `readTranscriptionConfig` only ever returns `mode: "live"` (macOS) or `mode: "rotating"` (OpenAI/Groq) (proven: src/transcription/config.ts:24-38)
- So the clip path (`SystemAudioCapture` + `assertWavHasAudio`, `src/main.ts:729-734`, `:826-837`) cannot be reached today (inferred: src/main.ts:821-824 — `supportsLive` is always true, so `toggleCapture` always goes live)
- `wav.ts` thresholds are byte counts for 48 kHz stereo s16 (192,000 B/s), not durations read from the header (proven: src/wav.ts:3-4)

## 1. Constants

| Constant | Value | Tag |
| --- | --- | --- |
| Helper sample rate | 48,000 Hz | (proven: native/audio-capture/main.swift:80) |
| Helper channel count | 2 (interleaved) | (proven: native/audio-capture/main.swift:81) |
| Bits per sample | 16, PCM format tag 1 | (proven: native/audio-capture/main.swift:262) |
| WAV header length | 44 bytes (12 RIFF + 24 fmt + 8 data) | (proven: native/audio-capture/main.swift:276-288) |
| Byte rate assumed by `wav.ts` | 48,000 × 2 × 2 = 192,000 B/s | (proven: src/wav.ts:4) |
| Default rotate interval | 15 s (no arg, non-numeric arg, or non-finite) | (proven: native/audio-capture/main.swift:470-471) |
| Interval clamp | min 3 s, max 30 s, fractions allowed | (proven: native/audio-capture/main.swift:471) |
| Interval passed by TS | `"8"` with a `transcribe` callback (cloud), `"5"` without (macOS speech) | (proven: src/live-session.ts:206) |
| Mixer capacity per chunk | 48,000 × 2 × 32 = 3,072,000 samples (32 s) | (proven: native/audio-capture/main.swift:248) |
| Mixer PTS sanity window | \|PTS − host now\| < 2 s | (proven: native/audio-capture/main.swift:244) |
| Mixer gain | each contribution `Int32(sample) / 2` | (proven: native/audio-capture/main.swift:255) |
| Float→s16 | clip to [−1, 1], × 32767, rounded | (proven: native/audio-capture/main.swift:355-356) |
| Drain delay after `stopCapture` | 200 ms | (proven: native/audio-capture/main.swift:184) |
| Chunk file mode | 0600 | (proven: native/audio-capture/main.swift:145) |
| Chunk names | `%04d.wav`, first is `0001.wav` | (proven: native/audio-capture/main.swift:416-417) |
| Fallback buffer-list size | 8 buffers | (proven: native/audio-capture/main.swift:304) |
| Video config (unused frames) | 128×128 BGRA, 1/5 s frame interval, no cursor, queueDepth 8 | (proven: native/audio-capture/main.swift:120-125) |
| `RECORDING` timeout (live) | 20,000 ms | (proven: src/live-session.ts:214-220) |
| `RECORDING` timeout (clip) | 20,000 ms | (proven: src/capture.ts:55-65) |
| Speech `READY` timeout | 180,000 ms | (proven: src/live-session.ts:161-166) |
| Per-chunk speech reply timeout | 180,000 ms | (proven: src/live-session.ts:349-352) |
| `FLUSHED` reply timeout | 5,000 ms | (proven: src/live-session.ts:96-101) |
| Clip stop SIGTERM fallback | 3,000 ms after `STOP` | (proven: src/capture.ts:119-121) |
| Cloud STT request timeout (per chunk) | 60,000 ms | (proven: src/transcription/cloud.ts:36) |
| Cloud "empty" file | ≤ 44 bytes rejects with `Captured audio is empty.` | (proven: src/transcription/cloud.ts:27) |
| `wavHasAudio` minimum data | 192,000 × 0.12 = 23,040 bytes (JS evaluates to exactly 23040) | (proven: src/wav.ts:30) |
| `assertWavHasAudio` minimum data | 192,000 × 0.2 = 38,400 bytes (exactly 38400) | (proven: src/wav.ts:9) |
| Peak threshold | 120 (\|s\| ≥ 120 counts as audio in both functions) | (proven: src/wav.ts:21) |
| Chunk text separator within a session | `" "` | (proven: src/live-session.ts:329) |
| Separator across pause/resume | `"\n\n"` (main.ts) | (proven: src/main.ts:77-78) |
| Live temp dir | `os.tmpdir()/meeting-copilot-live-XXXXXX` | (proven: src/live-session.ts:77) |
| Clip temp file | `os.tmpdir()/meeting-copilot-<Date.now()>.wav` | (proven: src/capture.ts:34) |

## 2. Helper CLI and lifecycle (`main.swift`, macOS only)

- Rotate mode is `audio-capture --rotate <dir> [seconds]`, chosen when argc is 3 or 4 and argv[1] is `--rotate` (proven: native/audio-capture/main.swift:469-473)
- Single-file mode is `audio-capture <file.wav>`, chosen when argc is 2 and argv[1] is not `--rotate` (proven: native/audio-capture/main.swift:475-479)
- Any other argv prints the usage text on stderr and exits 1. The text omits the optional interval: `Usage: audio-capture <file.wav>\n       audio-capture --rotate <dir>` (proven: native/audio-capture/main.swift:19)
- The source comes from env `AUDIO_SOURCE`, matched exactly against `system`, `microphone` or `both`. Missing or unrecognised values mean `system` (proven: native/audio-capture/main.swift:66-71)
- `AUDIO_SOURCE` reaches the helper because saved settings are copied into `process.env` and `spawn` passes no `env` option (inferred: src/settings.ts:58 — Node children inherit `process.env`, so a change applies at the next spawn)
- Single-file mode turns `both` into `system`, so it never mixes (proven: native/audio-capture/main.swift:485)
- Rotate mode first creates `<dir>` with intermediate directories. On failure it prints `<localizedDescription>` on stderr and exits 2 (proven: native/audio-capture/main.swift:511-516)
- Startup order: signal handlers and the stdin reader, then `startCapture()`, then open the first file and arm the timer, then print `RECORDING` (proven: native/audio-capture/main.swift:518-533)
- Any error thrown by `startCapture`, `beginFile` or `openFirst` prints `<localizedDescription>` on stderr and exits 2 (proven: native/audio-capture/main.swift:525-531)
- Stop triggers are stdin `STOP`, stdin EOF, SIGINT, SIGTERM and SCStream `didStopWithError`. All of them signal one gate that fires only once (proven: native/audio-capture/main.swift:56-63)
- The default SIGINT/SIGTERM actions are set to ignore, and dispatch sources turn the signals into a graceful stop, so SIGTERM does not kill the helper (proven: native/audio-capture/main.swift:437-442)
- Rotate shutdown: stop the stream, sleep 200 ms, close the last file, then print `CHUNK <path>`. If the summed data bytes of all chunks are 0, print the noAudio text on stderr and exit 3. Otherwise print `DONE` and exit 0 (proven: native/audio-capture/main.swift:534-542)
- Single-file shutdown is the same, except the file is not announced and the exit-3 test uses that one file's data bytes (proven: native/audio-capture/main.swift:499-507)
- A stream error prints `capture error: <desc>` and then follows the normal shutdown path, so it exits 0 (or 3) with no distinct code (proven: native/audio-capture/main.swift:214-217)
- A `STOP` that arrives before startup finishes still produces `RECORDING`, followed by an immediate shutdown, because `wait()` returns at once once the gate is set (inferred: native/audio-capture/main.swift:43-53 — the gate is checked under lock before suspending)

## 3. Wire protocol

| Direction | Line | When | Tag |
| --- | --- | --- | --- |
| stdout | `RECORDING` | stream started and first file opened (both modes) | (proven: native/audio-capture/main.swift:533) |
| stdout | `CHUNK <path>` | timer cut | (proven: native/audio-capture/main.swift:426-429) |
| stdout | `CHUNK <path>` | last file closed at shutdown | (proven: native/audio-capture/main.swift:399-402) |
| stdout | `FLUSHED <path>` | file closed in answer to stdin `FLUSH` | (proven: native/audio-capture/main.swift:388-391) |
| stdout | `DONE` | clean exit 0 (both modes) | (proven: native/audio-capture/main.swift:541) |
| stdin | `STOP` | trimmed and case-insensitive; stops and ends the reader | (proven: native/audio-capture/main.swift:451-454) |
| stdin | `FLUSH` | trimmed and case-insensitive; ignored in single-file mode (`flush: nil`) | (proven: native/audio-capture/main.swift:455-456) |
| stdin | anything else | ignored | (proven: native/audio-capture/main.swift:457-458) |
| stdin | EOF | treated as `STOP` | (proven: native/audio-capture/main.swift:461) |

- Each stdout line ends with `\n` and is flushed straight away (proven: native/audio-capture/main.swift:33-36)
- `<path>` is `URL.path` of `<dir>/NNNN.wav`, which is absolute because TS passes an absolute `mkdtemp` path (inferred: native/audio-capture/main.swift:418 — `appendingPathComponent` on the dir URL from argv)
- stderr carries only human-readable text (see §9) and is never parsed for protocol (inferred: src/live-session.ts:210-213 — TS only accumulates stderr for error messages)

## 4. Sources and permissions

- Every source goes through ScreenCaptureKit, including microphone-only, which uses SCK `captureMicrophone` (proven: native/audio-capture/main.swift:114-136)
- `capturesAudio` is on unless the source is `microphone`. `captureMicrophone` is on unless the source is `system` (proven: native/audio-capture/main.swift:115-116)
- `microphone` and `both` require macOS 15, otherwise `microphoneUnavailable`, exit 2 (proven: native/audio-capture/main.swift:94-95)
- Mic authorization: `notDetermined` shows the system prompt and a refusal gives `microphoneDenied`. Any status other than authorized also gives `microphoneDenied` (proven: native/audio-capture/main.swift:96-101)
- The mic is checked before Screen Recording, and Screen Recording is requested even for microphone-only (proven: native/audio-capture/main.swift:94-105)
- If the Screen Recording preflight fails, `CGRequestScreenCaptureAccess()` is called and its result is discarded (proven: native/audio-capture/main.swift:103-105)
- A missing Screen Recording grant then surfaces as the `SCShareableContent` error on stderr with exit 2 (inferred: native/audio-capture/main.swift:107 — the first SCK call that can throw)
- The display is the main display, falling back to the first. With no display: `noDisplay`, exit 2 (proven: native/audio-capture/main.swift:108-111)
- The filter is the whole display with no app or window exclusions, and `excludesCurrentProcessAudio = true` (proven: native/audio-capture/main.swift:113-117)
- No microphone device ID is ever set, so SCK uses the system default input (inferred: native/audio-capture/main.swift:114-125 — the config never assigns a device)
- A `.screen` output is always added (128×128 video), and its frames are dropped in the callback (proven: native/audio-capture/main.swift:187-196)
- The screen output seems to be there only because SCK needs one to run (inferred: native/audio-capture/main.swift:130 — the frames are never used)
- System audio and mic use the same serial `audioQueue`, so their callbacks never run concurrently (proven: native/audio-capture/main.swift:129-136)
- Info.plist strings: `NSMicrophoneUsageDescription` = `Meeting Copilot transcribes your microphone when you select it as an audio source.` and `NSScreenCaptureUsageDescription` = `Meeting Copilot needs to capture system audio to transcribe meeting clips.` (proven: native/audio-capture/Info.plist:11-14)
- Info.plist identity: bundle id `dev.gabrielocc.meeting-copilot.audio-capture`, name `audio-capture`, version `0.1.0` (proven: native/audio-capture/Info.plist:5-10)
- The plist is linked into the binary with `-sectcreate __TEXT __info_plist` (proven: package.json:10)
- On macOS, `main.ts` refuses to start when the mic is `denied` or `restricted` for `microphone`/`both`, with `Allow microphone access in macOS System Settings → Privacy & Security.` (proven: src/main.ts:812-814)

## 5. Sample formats at each stage

| Stage | Format / rule | Tag |
| --- | --- | --- |
| Requested from SCK | 48 kHz, 2 channels | (proven: native/audio-capture/main.swift:118-119) |
| Buffer extraction | `withAudioBufferList`, falling back to `CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer` | (proven: native/audio-capture/main.swift:292-327) |
| Planar input (≥ 2 buffers) | first two buffers interleaved L/R, length = shorter one | (proven: native/audio-capture/main.swift:332-343) |
| Single buffer | used as-is (assumed interleaved) | (proven: native/audio-capture/main.swift:344-345) |
| Sample type | Float32 when `kAudioFormatFlagIsFloat`, otherwise read as Int16 | (proven: native/audio-capture/main.swift:330-362) |
| Input rate / channels | from ASBD, default 48,000 / 2 when absent | (proven: native/audio-capture/main.swift:198-200) |
| System audio, not mixing | written raw, no rate/channel conversion | (proven: native/audio-capture/main.swift:208) |
| Mic, not mixing | `converted()` to 48 kHz stereo | (proven: native/audio-capture/main.swift:208) |
| Mixing | both sources `converted()`, summed in Int32 | (proven: native/audio-capture/main.swift:240) |
| On disk | s16le, 48 kHz, stereo, 44-byte header | (proven: native/audio-capture/main.swift:260-290) |

- `converted()` returns empty data when channels ≤ 0 or the rate is non-finite or ≤ 0 (proven: native/audio-capture/main.swift:220)
- `converted()` passes data through unchanged when it is already 2 ch at 48 kHz (proven: native/audio-capture/main.swift:221)
- Resampling is nearest-neighbour with a truncated index `Int(frame*ratio)` and `round(inFrames/ratio)` output frames, with no low-pass filter (proven: native/audio-capture/main.swift:226-231)
- Channel map: L = ch0, R = ch1 (or ch0 again for mono). Channels after the second are dropped (proven: native/audio-capture/main.swift:232-233)
- Integer formats other than Int16 (Int32, 24-bit) would be misread as Int16 (inferred: native/audio-capture/main.swift:350-362 — only the float flag is checked)

## 6. Mixer (only for `both` in rotate mode)

- Mixing happens only when `source == .both && rotating`. Every other combination appends each buffer directly to the open file (proven: native/audio-capture/main.swift:205-211)
- The timeline origin `mixStart` is the host clock when each file opens, so every chunk has its own timeline (proven: native/audio-capture/main.swift:152)
- A buffer's time is its PTS when that is finite and within 2 s of host-clock now. Otherwise it is `now − buffer duration` (proven: native/audio-capture/main.swift:241-244)
- A buffer lands at interleaved index `round((t − mixStart) × 48000) × 2` (proven: native/audio-capture/main.swift:245)
- The part of a buffer before `mixStart` is dropped, and so is anything past 32 s. The mix grows with zeros up to the write end (proven: native/audio-capture/main.swift:248-253)
- Gain: every sample from either source is added as `Int32(s) / 2` (truncating). The halving applies whenever the source is `both`, even if only one device delivers audio (proven: native/audio-capture/main.swift:255)
- Overlapping buffers from the same source add together rather than replacing each other (inferred: native/audio-capture/main.swift:254-256 — a single `+=` buffer with no per-source track)
- Clipping is a saturating Int32→Int16 conversion when the file closes. With /2 gain it only matters for overlaps (proven: native/audio-capture/main.swift:161-162)
- The mixed chunk stays in memory until the cut. It is written once at close, and `dataSize` is set to its byte length (proven: native/audio-capture/main.swift:161-166)
- Port target: a `Mixer` on one wall-clock timeline with half gain each when both sources run, emitting mono i16 at 16 kHz (proven: rust/docs/ARCHITECTURE.md:38)

## 7. Chunk cutting and FLUSH (`RotateWriter`)

- Rotation runs on one serial queue (`meeting.copilot.rotate`). The stdin thread enters it with `queue.sync` (proven: native/audio-capture/main.swift:369-393)
- `openFirst` opens `0001.wav` and arms the timer in the same step (proven: native/audio-capture/main.swift:381-386)
- The timer is a one-shot at `now + interval`. When it fires it closes the file, prints `CHUNK`, opens the next file and re-arms (proven: native/audio-capture/main.swift:422-433)
- `FLUSH` closes the file, prints `FLUSHED`, opens the next file and re-arms a full interval, so a flush restarts the countdown (proven: native/audio-capture/main.swift:388-393)
- The cut ignores the audio content. Without mixing, a buffer goes to whichever file is open when it arrives (inferred: native/audio-capture/main.swift:204-210 — writes go to the current `fileHandle`)
- A failure opening the next file is swallowed (`try?`) (proven: native/audio-capture/main.swift:412)
- After such a failure there is no open file, so samples are dropped and the next cut or `FLUSH` prints nothing (inferred: native/audio-capture/main.swift:157-160 — `endFile` returns nil without a current file)
- The final close at shutdown cancels the timer and reports the last file as `CHUNK`, never as `FLUSHED` (proven: native/audio-capture/main.swift:395-405)
- A chunk lasts at most one interval (≤ 30 s) plus dispatch delay. The 32 s mixer cap is the backstop (inferred: native/audio-capture/main.swift:248 — cap is 2 s above the max clamp)
- Port target: `Chunker` with `flush()` cutting immediately (proven: rust/docs/ARCHITECTURE.md:38)

## 8. WAV writing and file locations

| Offset | Field | Value | Tag |
| --- | --- | --- | --- |
| 0 | `RIFF` | ASCII | (proven: native/audio-capture/main.swift:276) |
| 4 | RIFF size | `36 + dataSize` (u32 LE) | (proven: native/audio-capture/main.swift:277) |
| 8 | `WAVE` | ASCII | (proven: native/audio-capture/main.swift:278) |
| 12 | `fmt ` | ASCII (trailing space) | (proven: native/audio-capture/main.swift:279) |
| 16 | fmt size | 16 | (proven: native/audio-capture/main.swift:280) |
| 20 | format | 1 (PCM) | (proven: native/audio-capture/main.swift:281) |
| 22 | channels | 2 | (proven: native/audio-capture/main.swift:282) |
| 24 | sample rate | 48,000 | (proven: native/audio-capture/main.swift:283) |
| 28 | byte rate | 192,000 | (proven: native/audio-capture/main.swift:284) |
| 32 | block align | 4 | (proven: native/audio-capture/main.swift:285) |
| 34 | bits | 16 | (proven: native/audio-capture/main.swift:286) |
| 36 | `data` | ASCII | (proven: native/audio-capture/main.swift:287) |
| 40 | data size | `dataSize` (u32 LE) | (proven: native/audio-capture/main.swift:288) |

- Each file starts with a header whose sizes are 0. The header is rewritten at close via `seek(0)` (proven: native/audio-capture/main.swift:154-170)
- If the header rewrite fails, stderr gets `wav header: <desc>` and the file keeps zero sizes (proven: native/audio-capture/main.swift:168-173)
- Files are created with mode 0600, and an existing file at the path is replaced (inferred: native/audio-capture/main.swift:144-147 — `createFile(contents: nil)` before opening for writing)
- Without mixing, `dataSize` grows with wrapping `&+=` (proven: native/audio-capture/main.swift:210)
- Helper lookup: `process.resourcesPath/audio-capture` when the app is packaged and that file exists, otherwise `__dirname/bin/audio-capture`. If neither exists: `Helper audio-capture not found. Run npm run build in the project.` (proven: src/native-bin.ts:4-13)
- Packaging copies `dist/bin/audio-capture` into resources as `audio-capture` (proven: package.json:32-36)

## 9. Error messages (verbatim) and exit codes

| Text | Source / when | Surface | Tag |
| --- | --- | --- | --- |
| `Usage: audio-capture <file.wav>\n       audio-capture --rotate <dir>` | bad argv | stderr, exit 1 | (proven: native/audio-capture/main.swift:475-477) |
| `No display found to capture audio from.` | no SCDisplay | stderr, exit 2 | (proven: native/audio-capture/main.swift:21) |
| `Microphone capture in Meeting Copilot requires macOS 15 or later.` | mic/both on macOS < 15 | stderr, exit 2 | (proven: native/audio-capture/main.swift:25) |
| `Microphone access is unavailable. Allow Meeting Copilot in Privacy & Security → Microphone.` | mic not authorized | stderr, exit 2 | (proven: native/audio-capture/main.swift:27) |
| `<error.localizedDescription>` | SCK, mkdir or FileHandle failure | stderr, exit 2 | (proven: native/audio-capture/main.swift:494-495) |
| `No audio reached the capture. Check the selected source and its macOS permission.` | 0 data bytes at stop | stderr, exit 3 | (proven: native/audio-capture/main.swift:23) |
| `capture error: <desc>` | SCStream stopped with error | stderr, then normal stop | (proven: native/audio-capture/main.swift:215) |
| `wav header: <desc>` | header rewrite failed | stderr, continues | (proven: native/audio-capture/main.swift:172) |
| `Already listening.` | `start()` while helpers exist | rejects | (proven: src/live-session.ts:71) |
| `Not listening.` | flush with no capture, or while stopping | rejects | (proven: src/live-session.ts:89) |
| `Timed out waiting for audio capture to flush.` | no `FLUSHED` within 5 s | rejects, then stops | (proven: src/live-session.ts:97) |
| `Stopped.` | pending waiters at stop | rejects | (proven: src/live-session.ts:124) |
| `Timed out waiting for SpeechAnalyzer. The first run may download an on-device English model; if a permission dialog appeared, allow Meeting Copilot Speech.` | no `READY` in 180 s | start rejects | (proven: src/live-session.ts:163) |
| `Speech helper exited (<code or ?>).` | speech exit with empty stderr | fail | (proven: src/live-session.ts:186) |
| `No session directory.` | capture started without dir | start rejects | (proven: src/live-session.ts:196) |
| `Timed out starting capture. Check Screen Recording permission for Terminal, Electron, and audio-capture.` | no `RECORDING` in 20 s, empty stderr | start rejects | (proven: src/live-session.ts:217) |
| `audio-capture exited (<code or ?>).` | helper exit with empty stderr | fail | (proven: src/live-session.ts:240) |
| `Bad STT output.` | non-JSON speech line | chunk rejects | (proven: src/live-session.ts:295) |
| `SpeechAnalyzer failed. Allow Meeting Copilot Speech in System Settings → Privacy → Speech Recognition.` | `ok:false` before READY with empty error | start rejects | (proven: src/live-session.ts:308) |
| `SpeechAnalyzer failed.` | chunk `ok:false` with empty error | chunk rejects | (proven: src/live-session.ts:325) |
| `Speech helper is not running.` | chunk sent after speech exit | chunk rejects | (proven: src/live-session.ts:346) |
| `Timed out waiting for SpeechAnalyzer.` | no chunk reply in 180 s | chunk rejects | (proven: src/live-session.ts:351) |
| `Speech app not found. Run npm run build in the project.` | no Speech.app (macOS live start) | start rejects | (proven: src/native-bin.ts:25) |
| `Speech helper binary not found. Run npm run build in the project.` | app present, binary missing | start rejects | (proven: src/native-bin.ts:33) |
| `Helper audio-capture not found. Run npm run build in the project.` | no helper binary | start rejects | (proven: src/native-bin.ts:10-12) |
| `Audio helper not found.` | helper lookup threw a non-Error | clip start | (proven: src/capture.ts:19) |
| `Timed out starting capture. Check Screen Recording permission for Terminal, Electron, and audio-capture.` | clip: no `RECORDING` in 20 s, empty stderr | clip start | (proven: src/capture.ts:61) |
| `Already recording.` | clip `start()` twice | clip start | (proven: src/capture.ts:33) |
| `audio-capture exited with code <code or ?>` (no period) | clip helper exited before RECORDING, empty stderr | clip start | (proven: src/capture.ts:71) |
| `No capture in progress.` | clip `stop()` idle | clip stop | (proven: src/capture.ts:93) |
| `Failed to finish capture (code <code>).` | clip exit ≠ 0 or file missing, empty stderr | clip stop | (proven: src/capture.ts:110) |
| `Capture recorded no system audio. Allow Screen Recording, keep YouTube/Meet playing, and record at least 1–2 seconds.` | < 38,400 data bytes | throws | (proven: src/wav.ts:11) |
| `Captured audio is silent. Raise the Mac volume (not muted) and play the video on the main display.` | peak < 120 | throws | (proven: src/wav.ts:23) |

- Wherever a TS message has a fallback, non-empty trimmed helper stderr replaces it. That covers both timeouts and both exit messages (proven: src/live-session.ts:215-217)

## 10. `RotatingLiveSession` and `MacosLiveSession` (`src/live-session.ts`)

- `LiveSessionError` is a plain `Error` subclass that only sets `name = "LiveSessionError"` (proven: src/live-session.ts:10-15)
- `CaptureError`, used on the clip path, is the same shape with `name = "CaptureError"` (proven: src/capture.ts:7-12)
- `wav.ts` throws plain `Error`s (proven: src/wav.ts:10-24)

- `MacosLiveSession` is an empty subclass, created with no `transcribe` callback and therefore driven by the speech helper (proven: src/live-session.ts:374)
- The cloud provider constructs `RotatingLiveSession((file) => this.transcribe(file, true))` once and reuses it, with `allowEmpty = true` (proven: src/transcription/cloud.ts:19-21)
- `active` is `!stopping && (capture || speech)`, so it is true from spawn onwards, before `RECORDING` (proven: src/live-session.ts:64-66)
- `start()` waits for any stop in progress, rejects with `Already listening.` if helpers exist, then clears `stopping`, the transcript and the STT chain (proven: src/live-session.ts:68-75)
- `start()` creates a fresh temp dir, then starts the speech helper (macOS only), then capture. On any failure it runs `stop()` and rethrows the original error (proven: src/live-session.ts:77-84)
- The speech helper is spawned as `speechBinaryPath() --watch` and is ready when it prints the exact line `READY` (proven: src/live-session.ts:150-155)
- `speechBinaryPath()` is `<Meeting Copilot Speech.app>/Contents/MacOS/SpeechTranscribe`, with the app taken from `process.resourcesPath` when packaged, else `__dirname/bin` (proven: src/native-bin.ts:15-36)
- Capture is spawned as `audio-capture --rotate <dir> <8|5>` with stdin, stdout and stderr all piped (proven: src/live-session.ts:206-209)
- Stdout is read as UTF-8 and split on `\n`. A trailing `\r` is stripped, empty lines are skipped, and a final partial line without `\n` is never delivered (proven: src/live-session.ts:17-33)
- Helper stderr is collected for the whole process lifetime, without a cap (proven: src/live-session.ts:210-213)
- Capture lines are ignored once stopping. `RECORDING` resolves start, `DONE` is ignored, and lines that do not match `^(CHUNK|FLUSHED) (.+)$` are ignored (proven: src/live-session.ts:255-263)
- Each chunk is appended to a single promise chain, so chunks are transcribed one at a time in arrival order (proven: src/live-session.ts:266)
- A rejected chunk calls `fail(error)`, which ends the whole session. One failed STT request (HTTP error, 60 s timeout) stops live listening (proven: src/live-session.ts:267-274)
- `transcribeChunk` skips the chunk when stopping or when `wavHasAudio` is false. Otherwise it calls the callback or sends the path to the speech helper (proven: src/live-session.ts:317-327)
- Non-empty text is appended with `" "` and `onTranscript` receives the whole accumulated transcript, not the delta. Nothing is appended once stopping (proven: src/live-session.ts:328-331)
- Every chunk file (silent, failed or transcribed) is deleted in `finally`, and unlink errors are ignored (proven: src/live-session.ts:332-338)
- `onTranscript` therefore fires once per non-empty chunk, after that chunk's STT finishes (inferred: src/live-session.ts:328-331 — the only call site)
- `flushAndTranscript()` requires a live capture process and not stopping, then registers a FIFO waiter and writes `FLUSH\n` (proven: src/live-session.ts:87-103)
- `FLUSHED` takes the oldest waiter and resolves it with that chunk's job promise. The outer promise adopts it, so flush also waits for every earlier chunk and for this one (proven: src/live-session.ts:275-278)
- The 5 s timer only covers the arrival of `FLUSHED`. On timeout it rejects and calls `stop()` because "The FLUSH protocol is ordered" (proven: src/live-session.ts:96-101)
- A stdin write error rejects with the Node error message and stops (proven: src/live-session.ts:103-107)
- Flush resolves to `transcript.trim()`, the whole session transcript and not just the flushed segment (proven: src/live-session.ts:109)
- If the flushed chunk's STT fails, flush rejects with that error and `fail()` also calls `onUnexpectedExit` with it (inferred: src/live-session.ts:266-278 — the same rejected `job` feeds both the waiter and the chain handler)
- `stop()` is idempotent while it runs. It returns the same promise and resets when that promise settles (proven: src/live-session.ts:112-116)
- `stopHelpers`: set `stopping`, detach both processes, reject waiters with `Stopped.`, send `STOP\n` with `end()` and `SIGTERM` to each straight away, wait for the STT chain, then `rm -rf` the dir (proven: src/live-session.ts:118-133)
- `stop()` does not wait for the helpers to exit, and the helper's final `CHUNK` arrives while stopping and is ignored (inferred: src/live-session.ts:256 — `onCaptureLine` returns early when `stopping`)
- An in-flight cloud request is not aborted by `stop()`. Its result is discarded (inferred: src/live-session.ts:328 — the `!this.stopping` guard; abort happens only on provider dispose, src/transcription/cloud.ts:64-67)
- `fail(err)` is ignored while stopping. Otherwise it rejects all waiters and stops, and calls `onUnexpectedExit(err)` only if neither the `READY` nor the `RECORDING` waiter was pending (proven: src/live-session.ts:247-253)
- An unexpected helper exit gives `stderr.trim()` or ``audio-capture exited (${code ?? "?"}).``. Spawn `error` events pass the raw Node error (proven: src/live-session.ts:235-243)
- Errors during startup therefore reject `start()` and never reach `onUnexpectedExit` (proven: src/live-session.ts:249-252)
- `main.ts` shows `onUnexpectedExit` errors as the `error` state with `err.message` and keeps the transcript for resume (proven: src/main.ts:1060-1064)
- `main.ts` ends a session with `flushAndTranscript()` then `stop()` in `finally` (proven: src/main.ts:722-728)
- `main.ts` flushes before every Ask AI so the prompt has fresh text (proven: src/main.ts:904)
- On quit, `main.ts` calls `capture.kill()` and `transcription.dispose()` without awaiting (proven: src/main.ts:1118-1123)

### Speech helper link (macOS only; the Windows port has no equivalent)

- TS writes `<wav path>\n` to speech stdin and waits for one JSON line `{ok,text,error}`. A single waiter slot is enough because the chain is serial (proven: src/live-session.ts:341-370)
- Parsing: a missing `ok` counts as success, and `text`/`error` are trimmed with `""` as the default (proven: src/live-session.ts:299-303)
- An `ok:false` before `READY` rejects start with the helper's error or the fallback text (proven: src/live-session.ts:304-311)
- The helper answers `READY` after auth and asset preparation, reads path lines until `STOP`, and maps "no speech" to `{ok:true,text:""}` (proven: native/speech-transcribe/main.swift:224-266)

## 11. Clip path: `SystemAudioCapture` (`src/capture.ts`), unreachable today (see §0)

- `start()` spawns `audio-capture <tmp>/meeting-copilot-<ms>.wav` and resolves once the accumulated stdout contains the substring `RECORDING`. The match is not per line (proven: src/capture.ts:34-83)
- Start timeout 20 s: kill the helper (which also deletes the WAV) and reject with stderr or the timeout text (proven: src/capture.ts:55-65)
- An exit before `RECORDING` rejects with stderr or ``audio-capture exited with code ${code ?? "?"}`` (proven: src/capture.ts:66-75)
- Once `RECORDING` arrives, the `exit` listener is removed, so nothing resets `proc` if the helper dies mid-recording (proven: src/capture.ts:79-80)
- `stop()` attaches a new stderr collector and exit listener, then writes `STOP\n` (falling back to SIGTERM if the write throws) and sends SIGTERM after 3 s. It has no overall timeout (proven: src/capture.ts:96-121)
- `stop()` resolves with the path only for exit code 0 when the file exists. Otherwise it rejects with stderr or ``Failed to finish capture (code ${code}).`` (proven: src/capture.ts:101-113)
- `kill()` sends SIGTERM, clears `proc` and unlinks the WAV (proven: src/capture.ts:125-141)
- `main.ts` handles the clip with `assertWavHasAudio`, then `transcribeWav`, and deletes the file in `finally` (proven: src/main.ts:729-734)

## 12. WAV checks (`src/wav.ts`)

- Both functions read the whole file and assume a 44-byte header. They never parse it (proven: src/wav.ts:3-7)
- `assertWavHasAudio` throws the "no system audio" text when the file is ≤ 44 bytes or holds < 38,400 data bytes (proven: src/wav.ts:8-13)
- It then scans every s16le sample from offset 44 for the peak magnitude (−32768 → 32768) and throws the "silent" text when the peak is below 120 (proven: src/wav.ts:15-25)
- `wavHasAudio` returns false below 23,040 data bytes (including files under 44 bytes) and true at the first \|sample\| ≥ 120 (proven: src/wav.ts:28-35)
- The live path uses only `wavHasAudio`, and only to skip a chunk silently. It never surfaces an error (proven: src/live-session.ts:319)
- At 16 kHz mono s16 (32,000 B/s), keeping the byte counts means 0.72 s and 1.2 s, while keeping the durations means 3,840 and 6,400 bytes (inferred: src/wav.ts:4 — 23,040 / 32,000 and 0.12 × 32,000)
- Which of the two the port means by "with the original thresholds" is undecided (unknown: integrator decision; rust/docs/ARCHITECTURE.md:38 does not say)
- The peak test runs after mixing, so in `both` mode it sees half-gain samples, and the port also downmixes to mono (inferred: native/audio-capture/main.swift:255 — the /2 happens before the file is written)

## 13. Windows port: replicate vs replace

| Aspect | Original (macOS) | Windows port | Tag |
| --- | --- | --- | --- |
| Process model | separate Swift helper, line protocol over stdio | replace: in-process `start_capture(source, tx)` sending `AudioFrame`s | (proven: rust/docs/ARCHITECTURE.md:46) |
| System audio | SCK display audio | replace: WASAPI loopback on the default render device | (proven: rust/docs/ARCHITECTURE.md:46) |
| Microphone | SCK `captureMicrophone`, macOS 15+ | replace: WASAPI default input | (proven: rust/docs/ARCHITECTURE.md:46) |
| Clock | host clock + PTS, 2 s sanity check | replace: one shared clock for `AudioFrame::at` | (proven: rust/docs/ARCHITECTURE.md:46) |
| Output format | 48 kHz stereo s16 | replace: 16 kHz mono i16 (`TARGET_RATE`) | (proven: rust/docs/ARCHITECTURE.md:38) |
| Mixer | /2 each in `both`, saturating to i16, shared timeline | replicate | (proven: rust/docs/ARCHITECTURE.md:38) |
| Resampler | nearest-neighbour, no filter | open: replicate or improve | (unknown: ARCHITECTURE.md names no resampling method) |
| Stereo→mono downmix | none (the original stays stereo) | open: average or one channel. This interacts with the 120 peak threshold | (unknown: ARCHITECTURE.md:38 says "mono" but no method) |
| Chunk rule | fixed timer 5 s / 8 s, restarted by flush | replace: quietest 50 ms between 6 s and 10 s (deliberate difference) | (proven: rust/docs/ARCHITECTURE.md:38) |
| Flush | cut now, wait for that chunk's STT, return the whole transcript trimmed | replicate | (proven: rust/docs/ARCHITECTURE.md:39) |
| STT ordering | serial chain, `" "` join, full transcript to `onTranscript` | replicate | (proven: rust/docs/ARCHITECTURE.md:39) |
| Silent-chunk skip | `wavHasAudio` on the file | replicate on bytes (`wav_has_audio(&[u8])`) | (proven: rust/docs/ARCHITECTURE.md:38) |
| One chunk failure ends the session | yes, via `fail()` | replicate | (inferred: src/live-session.ts:267-274 — parity rule in ARCHITECTURE.md:3) |
| Temp chunk files and dir | written, then unlinked / `rm -rf` | not needed: STT takes `Vec<u8>` | (inferred: rust/docs/ARCHITECTURE.md:37 — `transcribe(wav: Vec<u8>, …)`) |
| Startup / flush timeouts | 20 s `RECORDING`, 5 s `FLUSHED` | open: keep as device-open and cut deadlines | (unknown: ARCHITECTURE.md does not say) |
| macOS speech helper path | `SpeechTranscribe --watch`, 5 s chunks | no Windows equivalent listed | (inferred: rust/docs/ARCHITECTURE.md:37 — only `CloudTranscriber` in `stt`) |
| Permission texts | Screen Recording / Privacy & Security → Microphone | replace with Windows mic privacy (`ConsentStore\microphone`) | (proven: rust/docs/ARCHITECTURE.md:54) |
| Error strings | verbatim TS/Swift texts shown in UI | replicate wording where platform-neutral | (proven: rust/docs/ARCHITECTURE.md:15) |
| Clip path | `SystemAudioCapture` | unreachable in the original, port optional | (inferred: src/transcription/config.ts:24-38 — no `clip` mode is produced) |

## 14. Test coverage

- `tests/transcription.test.cjs` only exercises `TranscriptionService` forwarding with a fake live object (start/stop/flush/`onTranscript`/`onUnexpectedExit`) (proven: tests/transcription.test.cjs:185-228)
- Nothing tests `RotatingLiveSession`, `SystemAudioCapture`, `wav.ts` or the Swift helper directly. The lifecycle tests stub `./capture` and `./wav` (proven: tests/application-lifecycle.test.cjs:82-107)
- Every behaviour above is therefore cited from source, and the Rust tests have to be written from this spec (inferred: tests/transcription.test.cjs:1-13 — no `live-session` or `wav` import)

## Quirks / likely bugs

- The design doc's quietest-window chunker has no counterpart in the original, and its metric, window step and fallback are unspecified (proven: rust/docs/ARCHITECTURE.md:38)
- The clip-capture code (`SystemAudioCapture`, `assertWavHasAudio`, `finishCapture` else-branch) is dead because no config yields `mode: "clip"` (inferred: src/transcription/service.ts:20 — config.ts never returns `clip`)
- `both` mode halves both sources unconditionally, so a meeting heard only through one device is recorded about 6 dB quieter (proven: native/audio-capture/main.swift:255)
- In `both` mode the part of a buffer that straddles a cut is dropped (its earlier part is before the new `mixStart`, and the previous chunk is already written) (inferred: native/audio-capture/main.swift:249 — `start = max(0, firstSample)`)
- Without mixing, system audio is written with no format check. If SCK ever delivered anything other than 48 kHz stereo, the WAV header would be wrong (proven: native/audio-capture/main.swift:208)
- Planar input with more than 2 channels is interleaved as 2 channels, but `converted` still divides by the ASBD's channel count, which scrambles the frames (inferred: native/audio-capture/main.swift:332-343 — the interleave is fixed at 2 but `inputChannels` comes from ASBD, line 199)
- `try? openNewLocked()` hides a failure to open the next chunk. Later FLUSHes print nothing, so the TS side times out after 5 s and stops (inferred: native/audio-capture/main.swift:412 — with no open file `endFile` returns nil, and src/live-session.ts:96-101 handles the timeout)
- A `FLUSH` sent during startup (after spawn, before `openFirst`) opens `0001.wav`, then `openFirst` opens `0002.wav` over it, and no `FLUSHED` is emitted (inferred: native/audio-capture/main.swift:388-420 — `endFile` returns nil before the first file; `active` is already true, src/live-session.ts:64-66)
- A stream error still exits 0 when any audio was captured (proven: native/audio-capture/main.swift:214-217)
- TS reports such an error only through the stderr text `capture error: …` on the unexpected close (inferred: src/live-session.ts:236-242 — any close while not stopping becomes `fail(stderr.trim() || …)`)
- `stop()` sets `stopping` before sending `STOP`, so audio after the last flush (the final `CHUNK`) is never transcribed (inferred: src/live-session.ts:119 — `stopping` is set first and line 256 then drops every capture line)
- A failed flushed chunk is reported twice, once as the `flushAndTranscript` rejection and once through `onUnexpectedExit` (inferred: src/live-session.ts:266-278 — the same `job` rejection reaches the waiter and the chain handler)
- `flushAndTranscript` has no deadline once `FLUSHED` arrives. It can wait out the whole serial backlog (60 s per cloud chunk, 180 s per speech chunk) (proven: src/live-session.ts:95)
- After a flush timeout the waiter stays queued and is rejected again by `stop()`, which is harmless because a settled promise ignores it (inferred: src/live-session.ts:96-102 — the timer never removes it from `flushWaiters`)
- `stop()` deletes the temp dir without waiting for the helper to exit, so the helper may still be writing its last chunk into a removed dir (inferred: src/live-session.ts:125-131 — no wait on `close`)
- In `capture.ts`, a helper that dies mid-recording leaves `proc` set, and `stop()` then waits forever for an `exit` that already happened (inferred: src/capture.ts:80 — the exit listener is removed after `RECORDING`)
- `capture.ts` attaches no `error` listener to the child or its stdin, so a spawn failure or EPIPE would be an unhandled `error` event in the main process (inferred: src/capture.ts:35-44 — compare src/live-session.ts:234-235)
- In `capture.ts`, exit 3 (no audio) rejects `stop()` without deleting the WAV, and `finishCapture`'s `finally` is never reached (inferred: src/main.ts:730-734 — `capture.stop()` throws before the `try`)
- There is no SIGKILL escalation anywhere, and the helper treats SIGTERM as a graceful stop that it has already begun, so a hung `stopCapture` is never killed (inferred: native/audio-capture/main.swift:437-442 — the gate is idempotent)
- The exit texts differ between paths: live gives `audio-capture exited (N).`, clip gives `audio-capture exited with code N` (no period) (proven: src/capture.ts:71)
- In single-file mode the RIFF size `36 + dataSize` uses trapping `+`. Close to 4 GiB (about 6.2 h at 192,000 B/s) the helper would crash or write wrapped sizes (inferred: native/audio-capture/main.swift:277 — `dataSize` wraps with `&+=` at line 210, but the header sum is unchecked)
- Screen Recording permission is requested even for microphone-only capture, because the mic is captured through SCK (proven: native/audio-capture/main.swift:103-105)
- The usage text does not mention the optional `[seconds]` argument that TS always passes (proven: native/audio-capture/main.swift:19)
- Within a session chunks join with a space, and pause/resume segments join with a blank line in `main.ts`. Each `onTranscript` replaces the current segment rather than appending (proven: src/main.ts:77-78)
