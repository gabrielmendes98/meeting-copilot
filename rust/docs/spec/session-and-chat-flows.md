# Session and chat flows (Electron main process)
Source files covered: `src/main.ts` (primary), plus the parts of `src/agent.ts`, `src/transcribe.ts`, `src/transcription/service.ts`, `src/transcription/config.ts`, `src/live-session.ts`, `src/capture.ts`, `src/screenshot.ts`, `src/meeting-history.ts`, `src/meeting-modes.ts`, `src/context-files.ts`, `src/settings.ts`, `src/settings-config.ts`, `src/permissions.ts` that main.ts calls; tests `tests/application-lifecycle.test.cjs`, `tests/full-screenshot.test.cjs`.
Recorded 2026-11-28 from branch rust-app

Conventions: **[mac-guarded]** means code behind `process.platform === "darwin"`. On Windows the original takes the non-darwin branch, so the port must pick a Windows equivalent deliberately. **[mac-flavoured]** means unconditional code that only makes sense on macOS (dock, Mission Control, `screencapture`, `x-apple.` URLs, "macOS" or "Option" in strings). The tag citations are the evidence.
- The lifecycle test runs with `platform: 'darwin'`, `isFocused()` always true, and no `desktopCapturer`, `getAllDisplays`, `getCursorScreenPoint` or `getDisplayNearestPoint` mocks. Display/cursor branches therefore have code citations only (proven: tests/application-lifecycle.test.cjs:33,72,125)

## 0. Global state and shared primitives

| Variable | Initial | Meaning | Tag |
| --- | --- | --- | --- |
| `currentState` | `{status:"hidden",text:""}` | last overlay state sent | (proven: src/main.ts:51) |
| `latestReply` | `""` | last `answer` text; set by every `sendState("answer",…)` | (proven: src/main.ts:52,125) |
| `liveTranscript` | `""` | displayed transcript = `pausedTranscript` + `"\n\n"` + current live segment | (proven: src/main.ts:53,77-80) |
| `pausedTranscript` | `""` | transcript frozen at last pause/stop/unexpected exit | (proven: src/main.ts:70,744,1061) |
| `sessionStartedAt` | `null` | non-null means a session is open (listening or paused) | (proven: src/main.ts:69) |
| `busy` | `false` | single global mutex for long actions | (proven: src/main.ts:58,184-187) |
| `conversation` | `[]` | `ChatTurn[] {question, answer}` for follow-ups | (proven: src/main.ts:71) |
| `activeChat` | `null` | `AbortController` of the running `runChat` | (proven: src/main.ts:72) |
| `contextStartsAt` | `0` | char offset into `liveTranscript` where chat context begins | (proven: src/main.ts:73) |
| `useScreenContext` | `false` | "include my screen" toggle | (proven: src/main.ts:74) |
| `stealth`, `stealthTransition`, `stealthShortcutRegistered` | `false` | stealth flags | (proven: src/main.ts:59-62) |
| `screenShareProtection` | `false` | content protection independent of stealth | (proven: src/main.ts:60) |
| `overlaySuppressed` | `false` | user explicitly dismissed the overlay; blocks auto-show | (proven: src/main.ts:63,369-372) |
| `overlayOpacity` | `1` | renderer-side opacity, 0.3..1 | (proven: src/main.ts:64) |
| `startupError` | `""` | sticky configuration error shown in app state | (proven: src/main.ts:56) |
| `watchingTranscriptStart`, `transcriptUpdatedDuringStart` | `false` | detect transcript events during `transcription.start()` | (proven: src/main.ts:54-55,1065-1067) |
| `pendingWorkspacePage` | `null` | page to open once the workspace has loaded | (proven: src/main.ts:75) |

**sendState(status, text = "", label?)**, steps in order
- Builds `{status, text, label, stealth, opacity: overlayOpacity, shortcuts}` and stores it in `currentState`. `shortcuts` = `{record: HOTKEY, answer: SCREEN_ASSIST_HOTKEY, screenshot: SCREENSHOT_HOTKEY, fullScreenshot: FULL_SCREENSHOT_HOTKEY, toggle: OVERLAY_TOGGLE_HOTKEY, stealth: STEALTH_HOTKEY}`, raw accelerators (proven: src/main.ts:118-124)
- `status === "answer"` sets `latestReply = text` (proven: src/main.ts:125)
- Calls `publishAppState()`, then sends `overlay-state` to the overlay (proven: src/main.ts:126-127)
- `hidden`: hides the overlay and sets the tray recording indicator to `listeningActive()`, then returns (proven: src/main.ts:128-132)
- Permissions not ready: hides the overlay and returns, with no tray update (proven: src/main.ts:133)
- Otherwise `showInactive()` unless `overlaySuppressed`. If the overlay just became visible it sends `overlay-session`. Tray recording = `listeningActive() || status === "recording"` (proven: src/main.ts:134-137)
- Streaming answers never reveal an overlay the user dismissed (proven: src/main.ts:135; tests/application-lifecycle.test.cjs:194-198)

**publishAppState / appState / publishOverlaySession**
- `publishAppState` sends `app-state` with `appState()` to the workspace if it is alive. If the overlay is visible it also sends `overlay-session` (proven: src/main.ts:189-192)
- `appState()` fields: `permissions, overlay (currentState), latestReply, transcript (liveTranscript), busy, listening, sessionStartedAt, conversation, useScreenContext, chatActive, displays, languages, live, settings (publicSettings()), configurationError, screenShareProtection (stealth or screenShareProtection), stealth, stealthAvailable` (proven: src/main.ts:179-181)
- `configurationError` = `startupError`, else `Add your API keys in Settings to get started.` when `missingKeys()` is non-empty. If reading config throws (e.g. an unknown provider), the thrown message replaces it, startupError included (proven: src/main.ts:172-178)
- `stealthAvailable` = `process.platform === "darwin" && stealthShortcutRegistered` **[mac-guarded]** (proven: src/main.ts:181)
- `chatActive` = `activeChat !== null && !activeChat.signal.aborted` (proven: src/main.ts:180)
- `overlay-session` payload: `{startedAt, listening, busy, mode: modes.active().id, modes: [{id,title}], chatActive, useScreenContext, screenShareProtection, transcript}` (proven: src/main.ts:194-201)
- `listeningActive()` = `transcription.active || capture.active` (proven: src/main.ts:114-116)

**allowAppUse()**
- If `permissions.snapshot().ready`, returns true. Otherwise it hides the overlay, opens the workspace (the setup screen), publishes state and returns false. Every caller pays these side effects (proven: src/main.ts:423-429; tests/application-lifecycle.test.cjs:381-396)
- With `supported: false` (non-darwin), `granted` and `ready` are always true, so on Windows the gate never blocks unless the port adds its own (proven: src/permissions.ts:47-48; src/main.ts:1026)

**busy rules**
- Most entry points return silently when `busy`. Some throw `Wait for the current action to finish.`: `assertAgentReady`, `clearChatContext`, history edit/delete (proven: src/main.ts:537,542,841,852)
- JS is single-threaded, so every check-then-`setBusy(true)` is atomic. The Rust controller must keep each check and set in one critical section (inferred: src/main.ts:739-740 — no await between check and set)

## 1. App startup order

1. `app.setName("Meeting Copilot")` (proven: src/main.ts:1010)
2. `requestSingleInstanceLock()`. If it fails, `app.quit()` and nothing else runs (proven: src/main.ts:1011-1013)
3. A `second-instance` event calls `openApplication()` (proven: src/main.ts:1015-1017; tests/application-lifecycle.test.cjs:377-378)
4. `whenReady` → `loadEnv()`. It loads `.env` from `cwd`, `appPath` and `dirname(appPath)` with `override: false` (proven: src/main.ts:1020; src/env.ts:9-16)
5. `MeetingHistory(userData/meetings)` and `MeetingModes(userData/meeting-modes.json)` (proven: src/main.ts:1021-1022)
6. `modes.load()`. On failure, `startupError = "Saved meeting modes could not be loaded."` (proven: src/main.ts:1023)
7. `loadSettings()`. On failure, `startupError = "Saved settings could not be loaded. Review and save your settings again."`, which overwrites step 6's error. settings.json values are `Object.assign`ed over the `.env` values (proven: src/main.ts:1024; src/settings.ts:27)
8. `PermissionGate(userData/permission-setup.json)` with `supported: darwin`; non-darwin `readMedia` returns `"granted"` **[mac-guarded]** (proven: src/main.ts:1025-1042)
9. `await permissions.load()`, then `void refreshPermissions()`, which is not awaited (proven: src/main.ts:1043-1044)
10. `overlayOpacity = defaultOverlayOpacity()` from `OVERLAY_OPACITY` (integer 30..100, else 1), stored in `currentState` with the shortcuts (proven: src/main.ts:403-406,1045-1046; tests/application-lifecycle.test.cjs:134)
11. darwin only: activation policy `regular`, `await dock.show()`, dock icon `assets/app.png` **[mac-guarded]** (proven: src/main.ts:1047-1051; tests/application-lifecycle.test.cjs:131-132)
12. `overlay = createOverlay()`, hidden, see §14 (proven: src/main.ts:1052)
13. `registerApplicationIpc()` registers the workspace channels (proven: src/main.ts:1053)
14. Application menu: `Meeting Copilot` submenu with about, `Open Meeting Copilot`, separator, hide, hideOthers, unhide, separator, quit; then `editMenu` and `windowMenu` **[mac-flavoured]** (proven: src/main.ts:1054-1057)
15. `openApplication()`, unconditionally, so the workspace opens on every launch (proven: src/main.ts:1058; tests/application-lifecycle.test.cjs:136-137)
16. `createTray()` (proven: src/main.ts:1059)
17. `transcription.onUnexpectedExit` / `onTranscript` hooks (§2.9) (proven: src/main.ts:1060-1068)
18. Overlay channels `overlay-dismiss`, `overlay-action`, `overlay-height`, all synchronous after step 12 (proven: src/main.ts:1069-1096)
19. `registerHotkeys()` (§13) (proven: src/main.ts:1097)
20. If `permissions.snapshot().ready` and there is no `configurationError`, `await warmAgent()`. Failures are logged as `Failed to warm the agent:` (proven: src/main.ts:1098-1104)
- If the speech permission is needed (STT provider `macos`), `this.speech` is still `"unknown"` while the step-9 refresh is in flight. `ready` is false at step 20, so warm-up is skipped, and early `sendState`/hotkeys see a locked app (inferred: src/permissions.ts:34,45-48 — speech check spawns `/usr/bin/open -W`, seconds long)
- `activate` → `openApplication`; `window-all-closed` is a no-op, so the app lives in the tray (proven: src/main.ts:1107-1108; tests/application-lifecycle.test.cjs:373-376)
- A workspace `focus` event triggers `refreshPermissions()` (proven: src/main.ts:218)

## 2. Session lifecycle

### 2.1 States
| State | Condition | Tag |
| --- | --- | --- |
| Idle | `sessionStartedAt === null` and not listening; the last transcript stays in `liveTranscript` | (proven: src/main.ts:91-97; tests/application-lifecycle.test.cjs:271-273) |
| Starting | `busy`, overlay `recording`, `watchingTranscriptStart = true` | (proven: src/main.ts:776-781) |
| Listening | `sessionStartedAt !== null && listeningActive()` | (proven: src/main.ts:784,114-116) |
| Paused | `sessionStartedAt !== null && !listeningActive()` | (proven: src/main.ts:801; tests/application-lifecycle.test.cjs:307-309) |
| Stopping | `busy` while flushing, transcribing, archiving and generating notes | (proven: src/main.ts:738-752) |

### 2.2 Entry points and the transition each one causes
| Trigger | From Idle | From Listening | From Paused | Tag |
| --- | --- | --- | --- | --- |
| `HOTKEY` → `endOrStartSession` | start | **end** (archive) | **end** (archive) | (proven: src/main.ts:322,800-803,797) |
| `app-action "capture"` → `toggleCapture` | start | **end** | resume | (proven: src/main.ts:443,805-838; tests/application-lifecycle.test.cjs:305-314) |
| `app-action "pause"` | no listening guard: takes `busy`, sets `pausedTranscript = liveTranscript`, re-shows the overlay via `showStoppedRecording` (may show `Recording stopped. Your copilot is ready when you are.`) | pause | same as Idle (session stays paused) | (proven: src/main.ts:444,738-748,761-769) |
| `app-action "end"` / `overlay-action "end"` | no-op | end | end (`endPausedSession`) | (proven: src/main.ts:445,1089) |
| `overlay-action "audio"` | start | **pause** | resume | (proven: src/main.ts:1088) |
| Tray `Stop listening` (enabled only while listening) | n/a | end | n/a | (proven: src/main.ts:697-703) |
| Live helper crash (`onUnexpectedExit`) | n/a | → Paused + error | n/a | (proven: src/main.ts:1060-1064) |
- `app-action "pause"` from Idle still runs `stopListening(true)`: it takes `busy`, shows the stopped/answer state and writes `pausedTranscript = liveTranscript`. That stale value is wiped by `beginSession` on the next new session (inferred: src/main.ts:738-748,86 — no listening check)
- Every trigger is ignored silently while `busy`, e.g. during a streaming chat (proven: src/main.ts:441,739,755,808)

### 2.3 toggleCapture (start or resume)
1. `await refreshPermissions()`, then `allowAppUse()` (return on false), then `busy` check (return) (proven: src/main.ts:806-808)
2. If not listening, run the pre-checks. Any error goes to `sendState("error", msg)` and returns (proven: src/main.ts:809-820)
   - `missingTranscriptionKeys()` non-empty → `Add your transcription API key in Settings.` (proven: src/main.ts:811)
   - darwin with `AUDIO_SOURCE` of `microphone` or `both`, and mic status `denied`/`restricted` → `Allow microphone access in macOS System Settings → Privacy & Security.` **[mac-guarded]** (proven: src/main.ts:812-815)
3. `transcription.supportsLive` → `toggleLiveListening()` (§2.4); otherwise the clip path (§2.5) (proven: src/main.ts:821-824)

### 2.4 Live start/stop (toggleLiveListening)
1. Guard `busy`. If `transcription.active`, delegate to `stopListening()` (end, not pause) (proven: src/main.ts:771-772,797)
2. Save `previousTranscript = liveTranscript`, set `transcriptUpdatedDuringStart = false` and `watchingTranscriptStart = true` (proven: src/main.ts:775-777)
3. `liveTranscript = ""` for a new session, `pausedTranscript` for a resume, then `publishAppState()` (proven: src/main.ts:778-779; tests/application-lifecycle.test.cjs:266-268)
4. `sendState("recording", "Listening… " + listeningHint())`, no label. Hint = `Press ${displayHotkey(HOTKEY)} to end the session.`, or `End the session from Meeting Copilot.` when HOTKEY is empty (proven: src/main.ts:148-151,780)
5. `setBusy(true)`, `await transcription.start()` (proven: src/main.ts:781-783)
6. On success: `beginSession()` (only when `sessionStartedAt === null`: `sessionStartedAt = Date.now()`, `latestReply = ""`, `pausedTranscript = ""`, `conversation = []`, `contextStartsAt = 0`), then `refreshTray()` (proven: src/main.ts:82-89,784-785)
7. On error: restore `previousTranscript` unless a transcript arrived during start, `refreshTray()`, `sendState("error", msg)`. No session is opened (proven: src/main.ts:786-789; tests/application-lifecycle.test.cjs:320-325,369-372)
8. Finally: `watchingTranscriptStart = false`, `setBusy(false)` (proven: src/main.ts:790-793)
- `LiveSession.start()` resets its own accumulated text and stops its helpers on failure (proven: src/live-session.ts:68-85)

### 2.5 Clip path (non-live)
- If `capture.active`, run `stopListening()` (proven: src/main.ts:826)
- Otherwise: `setBusy(true)` → `await capture.start()` → `liveTranscript = ""` if new session → `beginSession()` → `refreshTray()` → `sendState("recording", "Recording… " + listeningHint())`. Errors: `refreshTray()` + `sendState("error")`. Finally `setBusy(false)` (proven: src/main.ts:827-837)
- **Unreachable in practice**: `readTranscriptionConfig` only returns `mode: "live"` (macos) or `"rotating"` (openai/groq), so `supportsLive` (`mode !== "clip"`) is always true. The test forces `supportsLive = false` on a mock (inferred: src/transcription/config.ts:24-37 — no branch returns "clip", read with service.ts:19-21 and test 247-252)

### 2.6 stopListening(pause = false)
1. Return if `busy`, else `setBusy(true)` (proven: src/main.ts:739-740)
2. `finishCapture()` (proven: src/main.ts:722-736)
   - live: `updateTranscript(await transcription.flushAndTranscript())`, then always `await transcription.stop()` (proven: src/main.ts:723-728)
   - clip: `capture.stop()` → `assertWavHasAudio` → `updateTranscript(await transcribeWav(file))`, then always delete the WAV (proven: src/main.ts:729-735)
3. `finally`, even if step 2 threw: `pausedTranscript = liveTranscript`. If not pausing, `await archiveSession()` (§2.7). Then `refreshTray()` (proven: src/main.ts:743-747)
4. `showStoppedRecording()`: re-send the current state if it is `answer`/`error`; else `sendState("answer", latestReply)` if there is a reply; else `sendState("idle", "Recording stopped. Your copilot is ready when you are.")`. Pause and end look identical (proven: src/main.ts:748,761-769; tests/application-lifecycle.test.cjs:242-246)
5. Any error (capture, archive) → `sendState("error", msg)`. Finally `setBusy(false)` (proven: src/main.ts:749-751)
- The overlay keeps the `recording` "Listening…" state for the whole of steps 2-3, notes generation included (inferred: src/main.ts:745,748 — no sendState before showStoppedRecording)
- The flush has a 5 s timeout: `Timed out waiting for audio capture to flush.` Stop errors include `Not listening.` (proven: src/live-session.ts:87-101; src/transcription/service.ts:63-67)
- WAV checks (clip only): `Capture recorded no system audio. Allow Screen Recording, keep YouTube/Meet playing, and record at least 1–2 seconds.` / `Captured audio is silent. Raise the Mac volume (not muted) and play the video on the main display.` **[mac-flavoured]** (proven: src/wav.ts:11,23)

### 2.7 archiveSession (persist + automatic notes)
1. Return if `sessionStartedAt === null` (proven: src/main.ts:92)
2. If `liveTranscript.trim()` is non-empty: `history.add(sessionStartedAt, liveTranscript)`. Empty sessions are **not** saved (proven: src/main.ts:93)
3. The saved meeting has a random UUID, title ``Meeting · ${toLocaleString(dateStyle medium, timeStyle short)}``, `endedAt = Date.now()`, trimmed transcript and `notes: ""`. It is written atomically to `meetings/<id>.json` with mode 0600 (proven: src/meeting-history.ts:44-52)
4. `sessionStartedAt = null`, `pausedTranscript = ""`. `liveTranscript`, `conversation`, `latestReply` and `contextStartsAt` are **kept** (proven: src/main.ts:94-95; tests/application-lifecycle.test.cjs:271-273)
5. `publishAppState()`, `publishOverlaySession()`. If saved, send `app-history-changed` (proven: src/main.ts:96-98)
6. If nothing was saved or `missingAgentKeys()` is non-empty, stop here (proven: src/main.ts:99)
7. `await generateMeetingNotes(transcript)`: 60,000-char sections, one request each, then a combining request when there are more than one. A truthy result is saved with `history.edit(id, title, notes)` (proven: src/main.ts:100-102; src/agent.ts:127-142; tests/application-lifecycle.test.cjs:274-277)
8. Errors are swallowed with `console.warn("Automatic meeting notes failed:", error.name)` and notes stay `""`. Finally `app-history-changed` is sent again (proven: src/main.ts:103-107; tests/application-lifecycle.test.cjs:312-319)
- Notes over 120,000 chars make `history.edit` throw `Notes must contain at most 120000 characters.`, which the same catch swallows (inferred: src/meeting-history.ts:67 — boundedText inside edit)
- Step 7 runs under `stopListening`'s or `endPausedSession`'s `busy`, so the whole app is locked until notes finish (proven: src/main.ts:745,757)

### 2.8 endPausedSession
- Return if `busy` or no session. Otherwise `setBusy(true)`, `await archiveSession()`, `setBusy(false)`. No `sendState`: the overlay keeps its last state and there is no catch, so errors reject to the caller (proven: src/main.ts:754-759)

### 2.9 Transcript events and helper failure
- `onTranscript(text)`: `text` is the **whole** accumulated text of the current live segment, joined with spaces. Main sets `liveTranscript = [pausedTranscript, text.trim()].filter(Boolean).join("\n\n")` and publishes (proven: src/live-session.ts:328-330; src/main.ts:77-80,1065-1068; tests/application-lifecycle.test.cjs:264-265,318)
- `onUnexpectedExit(err)`: `pausedTranscript = liveTranscript`, `refreshTray()`, `sendState("error", err.message)`. The session stays open (Paused) (proven: src/main.ts:1060-1064)
- It fires only for failures after start, not during start or after stop (proven: src/live-session.ts:247-253)
- `resetTranscription()` disposes the service and creates a new one, carrying both callbacks over (proven: src/transcribe.ts:10-16)

## 3. Tray (and tray indicator)
| # | Label | Enabled | Click | Tag |
| --- | --- | --- | --- | --- |
| 1 | `Open Meeting Copilot` | always | `openApplication` | (proven: src/main.ts:692) |
| 2 | `Enter stealth mode: ${displayHotkey(STEALTH_HOTKEY)}` (default `Enter stealth mode: Option+Shift+S`) | `stealthShortcutRegistered` | `toggleStealthMode` | (inferred: src/main.ts:693,141 — default `Alt+Shift+S` with Alt→Option) |
| 3 | `Settings` | always | `openWorkspacePage("settings")` | (proven: src/main.ts:694) |
| 4 | `History` | always | `openWorkspacePage("history")` | (proven: src/main.ts:695) |
| – | separator | | | (proven: src/main.ts:696) |
| 5 | `Stop listening` | `listeningActive()` | `stopListening()` (end + archive) | (proven: src/main.ts:697-703) |
| – | separator | | | (proven: src/main.ts:704) |
| 6 | `Quit` | always | `app.quit()` | (proven: src/main.ts:705-710) |
- The menu is a snapshot: enabled states and labels change only when `refreshTray()` rebuilds it (start, stop, settings save, hotkey registration, stealth exit) (proven: src/main.ts:165-169,746,785,1007)
- Tray clicks skip the permission gate, except stealth-enable through `allowAppUse` (proven: src/main.ts:266,692-710)
- Icon `assets/trayTemplate@2x.png` at scale 2 as a template image, or an empty image if missing (proven: src/main.ts:594-604)
- Initial tooltip is `Meeting Copilot` (proven: src/main.ts:714-720)
- Recording indicator: `setTitle("●")` or `""` (menu-bar text **[mac-flavoured]**, no Windows equivalent). Tooltip `Meeting Copilot — listening` when `transcription.active`, else `Meeting Copilot — recording`; idle `Meeting Copilot` (proven: src/main.ts:153-163)
- The tooltip reads `Meeting Copilot — recording` between live `sendState("recording")` and a successful start, then changes on `refreshTray` (inferred: src/main.ts:137,159,780-785 — `transcription.active` still false)
- `displayHotkey` only rewrites `Alt+` to `Option+` **[mac-flavoured]**; a Windows port should show `Alt+` (proven: src/main.ts:140-142)

## 4. Quit / cleanup
- `before-quit`: if a session is open and `liveTranscript.trim()` is non-empty, `history.add(sessionStartedAt, liveTranscript)` runs synchronously with **no flush and no notes**, then `sessionStartedAt = null`. Errors are logged as `Could not save meeting transcript on quit:` (proven: src/main.ts:1110-1116)
- `will-quit`: `globalShortcut.unregisterAll()`, `activeChat?.abort()`, `capture.kill()` (SIGTERM + delete temp WAV), `void transcription.dispose()`, `void disposeAgent()`. Nothing is awaited (proven: src/main.ts:1118-1124; src/capture.ts:125-141)
- Audio captured but not yet transcribed at quit is lost, and in clip mode the whole current clip is lost (inferred: src/main.ts:1111-1113 — no finishCapture on quit)

## 5. runChat(question, useScreen, smart = false)
- Callers: `app-chat` (smart from renderer), `overlay-action "chat"` (smart always false), `askShortcut` (`""`, `useScreenContext`), `improveSolution` (smart true) (proven: src/main.ts:487-490,1087,247,887)
1. Return `false` if `busy`. `await refreshPermissions()`, then re-check `busy` (proven: src/main.ts:891-893)
2. `!allowAppUse()` → throw `Complete macOS permission setup before asking AI.` (proven: src/main.ts:894)
3. `assertAgentReady()` throws `Wait for the current action to finish.` or `Add your AI provider key in Settings.` These throws happen before any `sendState`, so the overlay shows nothing unless the caller catches (proven: src/main.ts:840-843,895)
4. New `AbortController` → `activeChat`. Remember `previousReply = latestReply`. `setBusy(true)` (proven: src/main.ts:897-900)
5. If `useScreen`: `image = await withWindowsHidden(captureContextDisplay)` (§8) (proven: src/main.ts:902)
6. `throwIfAborted()`. If `transcription.active`: `updateTranscript(await transcription.flushAndTranscript())`, then `throwIfAborted()` (proven: src/main.ts:903-905)
7. `sendState("thinking", "Thinking…", "Ask AI")` (proven: src/main.ts:906)
8. `askWithContext` gets `question`; `transcript` = `liveTranscript.slice(contextStartsAt)` only while a session is open (listening **or** paused), else `undefined`; `history: conversation`; `mode: modes.active().instructions`; `referenceIds: modes.active().referenceIds`; `screenshot: image`; `smart`; `signal` (proven: src/main.ts:907-911; tests/application-lifecycle.test.cjs:279-286)
9. Streaming: each chunk is the full text so far. If not aborted, `sendState("answer", full, "Ask AI")` (proven: src/main.ts:911)
10. After completion: `throwIfAborted()`. An empty answer throws `The provider did not return a response.` (proven: src/main.ts:912-913)
11. Store the turn: `conversation = [...conversation.slice(-15), {question: question || (useScreen ? "Ask about my screen" : "Ask about this session"), answer}]`, at most 16 turns kept (proven: src/main.ts:914)
12. `sendState("answer", answer, "Ask AI")`, return `true` (proven: src/main.ts:915-916)
13. Abort (any error while `signal.aborted`): `latestReply = previousReply`, `sendState("idle", "Response stopped.", "Ask AI")`, return `false`. The conversation is unchanged (proven: src/main.ts:918-922; tests/application-lifecycle.test.cjs:287-296)
14. Other errors: `sendState("error", msg)` and rethrow (proven: src/main.ts:923-924)
15. Finally: delete the screenshot file, `activeChat = null`, `setBusy(false)` (proven: src/main.ts:925-928)
- Inside `askWithContext`, only the last 8 turns are sent, each answer cut to 24,000 chars (proven: src/agent.ts:109)
- The transcript is cut to its last 80,000 chars, unless `archive` (proven: src/agent.ts:110)
- The reference context comes from `getAgentContext(referenceIds)`, skipped when `archive` (proven: src/agent.ts:105)
- The `smart` flag appends `For technical work, verify assumptions and mention relevant edge cases.` (proven: src/agent.ts:118)
- An empty question appends the "latest actionable question" instruction (proven: src/agent.ts:119)
- Question validation at IPC level: `boundedText(question, 4000, "Question", optional = useScreen === true or a session is open)`. Errors: `Question must contain between 1 and 4000 characters.` or `Question must contain at most 4000 characters.` The value is trimmed (proven: src/main.ts:489,1087; src/meeting-history.ts:16-21)
- An overlay `stop-chat` or `app-chat-cancel` during step 5 or 6 lands at the next `throwIfAborted` → `Response stopped.` (proven: src/main.ts:879-882,903-905)

## 6. improveSolution
- `busy` → return `false`. Empty `conversation` → throw `Ask for a solution first.` (proven: src/main.ts:884-886; tests/application-lifecycle.test.cjs:352-353)
- Otherwise `runChat(<fixed prompt>, false, true)` with the prompt `Improve the previous programming solution. Use the same problem, constraints and language. Explain the bottleneck, provide the improved complete code, compare time and auxiliary space complexity, and briefly check an edge case. If already optimal, explain why instead of inventing an improvement.` No screenshot is taken; history is reused (proven: src/main.ts:887; tests/application-lifecycle.test.cjs:340-346)
- Overlay `improve-solution` while busy returns `false` without a request (proven: src/main.ts:885; tests/application-lifecycle.test.cjs:347-350)

## 7. Region and full screenshot (runScreenshot)
- `toggleScreenshot` = `runScreenshot(captureRegion, askFromScreenshot)`. `toggleFullScreenshot` = `runScreenshot(capturePrimaryDisplay, askFromFullScreenshot)` (proven: src/main.ts:971-977)
1. `await refreshPermissions()`. Then `allowAppUse()` (silent return), `busy` (silent return), `checkConfiguration(true)` (proven: src/main.ts:935-938)
2. `checkConfiguration(true)` fails when agent keys are missing: `sendState("error", "Add your API keys in Meeting Copilot → Settings to get started.")` and return (proven: src/main.ts:979-988; tests/application-lifecycle.test.cjs:364-367)
3. Remember the overlay's visibility, hide it, `setBusy(true)`, wait **80 ms** (proven: src/main.ts:940-945)
4. Hide the workspace if visible. `pngPath = await capture()`. Finally re-show the workspace with `show()` (focuses) unless stealth or transitioning (proven: src/main.ts:946-949; tests/application-lifecycle.test.cjs:327-336)
5. `null` path (region selection cancelled): re-show the overlay if it was visible and not suppressed, then return with **no state change** (proven: src/main.ts:950-953)
6. `sendState("thinking", "Reading the screenshot…")`, no label (proven: src/main.ts:954)
7. `ask(png, full => sendState("answer", full), activeMode.referenceIds, activeMode.instructions)`. Neither transcript nor conversation is sent (proven: src/main.ts:955-956; src/agent.ts:57-71)
8. `text = answer || "The request wasn't clear."` (proven: src/main.ts:957)
9. Store the turn: `conversation = [...slice(-15), {question: "Solve the problem in my screenshot", answer: text}]` for both kinds (proven: src/main.ts:958; tests/application-lifecycle.test.cjs:339)
10. `sendState("answer", text)`, no label, then `clipboard.writeText(text)` (proven: src/main.ts:959-960; tests/application-lifecycle.test.cjs:330,337-338)
11. Errors → `sendState("error", msg)`, nothing rethrown. Finally unlink the PNG and `setBusy(false)` (proven: src/main.ts:961-968; tests/application-lifecycle.test.cjs:355-358)
- There is no `AbortController`, so stop-chat cannot cancel a screenshot answer and `chatActive` stays false (proven: src/main.ts:931-969)
- Capture: region = `/usr/sbin/screencapture -i -x <tmp>.png`, where a non-zero exit or empty file → `null`. Full = `screencapture -x -m` (main display). Failure → `Could not capture the primary display. Check Screen Recording permission.` **[mac-flavoured]** (proven: src/screenshot.ts:7-46; tests/full-screenshot.test.cjs:33-40)
- A busy full screenshot is ignored; through `app-action` the guard at line 441 fires first, and through the hotkey the guard at line 937 does (proven: src/main.ts:441,937; tests/application-lifecycle.test.cjs:360-362)

## 8. Screen assist (askShortcut + captureContextDisplay)
- `SCREEN_ASSIST_HOTKEY` → `askShortcut`, steps below (proven: src/main.ts:336)
1. Guards: `allowAppUse()`, then `busy` → return (proven: src/main.ts:240-241)
2. Overlay visible and focused, not stealth → send `overlay-ask-shortcut` (proven: src/main.ts:242-243)
3. Else workspace visible and focused, not stealth → send `app-ask-shortcut` (proven: src/main.ts:244-245; tests/application-lifecycle.test.cjs:154-155)
4. Else if `useScreenContext` or a session is open → `runChat("", useScreenContext)`; rejections → `sendState("error", message)` (proven: src/main.ts:246-247)
5. Else show the overlay if hidden (`toggleOverlayVisibility`). If not stealth, focus it and send `overlay-focus-composer` (proven: src/main.ts:248-254)

- `withWindowsHidden(cb)`: hide the overlay, hide the workspace if it was visible, wait **100 ms**, run `cb` (proven: src/main.ts:861-869)
- `withWindowsHidden` finally re-shows the workspace if it was visible and not in stealth (`show()` if it was focused, else `showInactive()`), and re-shows the overlay if it was visible and not suppressed (proven: src/main.ts:870-876)
- `captureContextDisplay()`: if `desktopCapturer` or `screen.getCursorScreenPoint` is missing → `capturePrimaryDisplay()` (proven: src/main.ts:635)
- Display: if `OVERLAY_DISPLAY` is `cursor` **or unset**, the display nearest the cursor; else `selectedDisplay()` (proven: src/main.ts:636-637)
- Thumbnail scaled by `min(1, 2048 / max(w, h))`; the source is matched by `display_id` (proven: src/main.ts:638-643)
- No source or empty image → `Could not read this display. Allow Screen Recording in macOS System Settings.` **[mac-flavoured]** (proven: src/main.ts:644)
- The PNG is written to `tmpdir/meeting-copilot-<uuid>.png` (`wx`, 0600) (proven: src/main.ts:645-646; src/screenshot.ts:51-55)

## 9. clearChatContext, cancelChat, setScreenContext
- `clearChatContext` throws `Wait for the current action to finish.` when busy (proven: src/main.ts:852)
- Otherwise it sets `conversation = []`, `contextStartsAt = liveTranscript.length` (later chats see only new transcript) and `latestReply = ""`. Then it calls `sendState(overlay visible ? "idle" : "hidden", "")` and sends `app-new-chat` and `overlay-new-chat` (proven: src/main.ts:853-858; tests/application-lifecycle.test.cjs:298-300)
- `CLEAR_CHAT_HOTKEY` checks `!busy` first, so it never throws (proven: src/main.ts:337)
- `cancelChat`: `activeChat?.abort()`, `publishAppState()`. A no-op when idle (proven: src/main.ts:879-882)
- `setScreenContext(enabled)`: a non-boolean → `Invalid screen setting.`. Otherwise sets `useScreenContext` and publishes (proven: src/main.ts:845-849; tests/application-lifecycle.test.cjs:163-165)

## 10. Chat over saved meetings and history notes
`app-history-ask(id, question, query)`:
1. `assertAgentReady()`. `question` goes through `boundedText(…, 4000, "Question")` (required) (proven: src/main.ts:574-575)
2. Selection: `id === null` → `history.list(query ≤ 300).slice(0, 8)`, each loaded in full; else `[history.get(id)]`. An empty selection → `No matching meetings.` (proven: src/main.ts:576-577)
3. Transcript = JSON array of `{title, date: ISO, transcript, notes}`. Single meeting: transcript cut to 75,000 and notes to 20,000 chars; several: 7,000 and 2,000 (proven: src/main.ts:578-582)
4. `setBusy(true)`, `askWithContext({question, transcript, archive: true}, noop)`, `setBusy(false)`, then return the answer string (proven: src/main.ts:583-585; tests/application-lifecycle.test.cjs:301-303)
- It does not stream, cannot be cancelled, and does not touch `conversation`, overlay state or `latestReply` (proven: src/main.ts:584)
- `archive: true` drops reference docs, mode and coding rules and keeps the full transcript (proven: src/agent.ts:105,110,116-117; tests/full-screenshot.test.cjs:84-85)

- `app-history-export(id, copy)`: `copy === true` puts `history.markdown(id)` on the clipboard and returns `true`. The markdown is `# title`, ISO start, `## Notes`, notes, `## Transcript`, transcript, joined by blank lines (proven: src/main.ts:547-552; src/meeting-history.ts:96-99)
- Otherwise the title is sanitised with `/[^\p{L}\p{N} ._-]/gu` → space and trimmed, with fallback `Meeting`. The save dialog defaults to `<name>.md` with filter `Markdown`/`md`. Cancel → `false`; else the file is written with mode 0600 → `true` (proven: src/main.ts:553-559)
- `app-history-notes(id)` runs `assertAgentReady()`, `history.get`, `setBusy(true)`, `generateMeetingNotes`. An empty result → `The provider did not return notes.`. It returns `history.edit(id, title, notes)` and calls `setBusy(false)` in finally (proven: src/main.ts:561-571)

## 11. Stealth mode and screen-share protection
- `setStealthMode(enabled)`, steps below (proven: src/main.ts:265-313)
1. Enabling with `!allowAppUse()` → return. If `stealthTransition`, or `enabled === stealth`, return (proven: src/main.ts:266-267)
2. Non-darwin → throw `Stealth mode currently supports macOS only.` **[mac-guarded]** (proven: src/main.ts:268)
3. Enabling without `stealthShortcutRegistered` → throw `Configure an available stealth shortcut in Settings before enabling stealth mode.` (proven: src/main.ts:269; tests/application-lifecycle.test.cjs:257-262)
4. `stealthTransition = true` (proven: src/main.ts:270)
5. **Enable**, in order: content protection on both windows; overlay not focusable and click-through (`setIgnoreMouseEvents(true)`); both windows hidden in Mission Control; workspace `setSkipTaskbar(true)`; `stealth = true`; hide the workspace; **destroy the tray**; activation policy `accessory`; `dock.hide()`; create the overlay if missing (proven: src/main.ts:273-286; tests/application-lifecycle.test.cjs:167-185)
6. If the overlay status is `hidden`: `sendState("idle", "Stealth mode is on. ${displayHotkey(STEALTH_HOTKEY)} restores the app.\n${displayHotkey(HOTKEY)} starts or stops listening. Screen-share invisibility is not guaranteed.", "Stealth")`. Else re-send the current state (proven: src/main.ts:287-289)
7. **Disable**: activation policy `regular` and `await dock.show()`. If that throws, revert to accessory, hide the dock and rethrow (proven: src/main.ts:291-298)
8. Then: content protection = `screenShareProtection` on both; overlay focusable, not click-through; not hidden in Mission Control; `setSkipTaskbar(false)`; `stealth = false`; recreate the tray; `refreshTray()`; re-send the current state (proven: src/main.ts:299-309; tests/application-lifecycle.test.cjs:213-227)
9. Finally `stealthTransition = false`, `publishAppState()`. After a successful disable, `openApplication()` (proven: src/main.ts:311-312)
- `toggleStealthMode` routes errors to `sendState("error", msg)` (proven: src/main.ts:315-319)
- `app-action "stealth"` awaits it and rejects with the error instead (proven: src/main.ts:439)
- Stealth works while `busy`: the workspace action handles it before the busy check (proven: src/main.ts:439-441; tests/application-lifecycle.test.cjs:167-171)
- The stealth hotkey bypasses the permission gate only while stealth is on, to get out (proven: src/main.ts:344)
- While stealth is on, `openApplication` and `openWorkspacePage` are no-ops, so activate and second-instance do nothing (proven: src/main.ts:204,232; tests/application-lifecycle.test.cjs:186-187)
- While stealth is on, every `overlay-action` returns `undefined` (proven: src/main.ts:1073)
- While stealth is on, `app-save-settings` → `Turn off stealth mode before changing settings.` and `app-context-add` → `Turn off stealth mode before importing documents.` (proven: src/main.ts:454,590; tests/application-lifecycle.test.cjs:188-189)
- The overlay toggle still works in stealth and keeps the user's explicit hide (proven: src/main.ts:374-383; tests/application-lifecycle.test.cjs:179,190-198)
- `toggleScreenShareProtection`: runs `allowAppUse()`, flips the flag, applies `stealth || screenShareProtection` to both windows and publishes. It is independent of stealth (proven: src/main.ts:257-263; tests/application-lifecycle.test.cjs:229-241)
- Windows port: there is no dock, activation policy or Mission Control. Content protection maps to `WDA_EXCLUDEFROMCAPTURE`, and skip-taskbar maps to a tool window. The original rejects stealth on non-darwin, so enabling it on Windows is a parity decision for `PARITY.md` (inferred: src/main.ts:268 — non-darwin branch throws)

## 12. Settings save (`app-save-settings`)
1. `authorize` (§16). Stealth or transition → `Turn off stealth mode before changing settings.` (proven: src/main.ts:453-454)
2. Busy, an open session or listening → `Stop listening and wait for the current action before changing settings.` (proven: src/main.ts:455; tests/application-lifecycle.test.cjs:140-141)
3. `validateSettings(input)`. Errors, verbatim: `Invalid settings.`; `Enter a value for ${key}.` (every non-shortcut key and `STEALTH_HOTKEY` are required); `${key} is too long.` (over 200); `Choose a supported agent provider.`; `Choose a supported transcription provider.`; `Choose a supported language.`; `Choose an audio source.`; `Choose a display.`; `Choose a login preference.`; `Overlay opacity must be a whole percentage between 30 and 100.`; `Each action needs a different shortcut.`; `Invalid API key.` (proven: src/main.ts:456; src/settings-config.ts:53-80)
4. Snapshot the previous `AUTO_LAUNCH`, `OVERLAY_DISPLAY` and each shortcut env value, then `globalShortcut.unregisterAll()` (proven: src/main.ts:457-460)
5. Register each non-empty new shortcut. A failure throws `Cannot register ${accelerator}. Choose a different shortcut.` (proven: src/main.ts:462-464; tests/application-lifecycle.test.cjs:143)
6. `saveSettings(settings)` writes settings.json atomically with `shortcutVersion: "2"` (mode 0600) and encrypts secrets with safeStorage; encryption unavailable → `macOS credential encryption is unavailable. Settings were not saved.`. Only then is `process.env` updated (proven: src/main.ts:465; src/settings.ts:44-59)
7. `stealthShortcutRegistered = true`, unconditionally (proven: src/main.ts:466)
8. On any error in steps 5-7: `unregisterAll()`, restore the shortcut env vars, `registerHotkeys()` (the old set, §13), rethrow. Nothing is saved (proven: src/main.ts:467-474; tests/application-lifecycle.test.cjs:143-145,254-256)
9. `setBusy(true)`, then: `overlayOpacity` = the new `OVERLAY_OPACITY`; if `AUTO_LAUNCH` changed and darwin, `setLoginItemSettings({openAtLogin})` **[mac-guarded]**; if `OVERLAY_DISPLAY` changed, `resetOverlayLayout()`; `publishOverlayAppearance()`; `await resetAgent()`; `await resetTranscription()`; `startupError = ""`; finally `setBusy(false)` and `refreshTray()` (proven: src/main.ts:475-484; tests/application-lifecycle.test.cjs:146-150)
10. Returns `publicSettings()` (proven: src/main.ts:485)
- "Changed" compares against the previous env, or the defaults `off`/`primary` when unset (proven: src/main.ts:478-479)
- If `resetAgent`/`resetTranscription` throws, the settings are already persisted but the IPC rejects and `startupError` keeps its old value (inferred: src/main.ts:465,481-483 — save precedes reset, no catch)
- Windows port: auto-launch must use the HKCU Run key, because the original never applies it off macOS (inferred: src/main.ts:478 — darwin guard)

## 13. Hotkeys
- Defaults are in src/settings-config.ts:16-24. Every handler is wrapped: it runs only if `(key === STEALTH_HOTKEY && stealth) || allowAppUse()`, so a locked app opens the setup window instead (proven: src/main.ts:341-346; tests/application-lifecycle.test.cjs:390-395)

| Key | Default | Action | Tag |
| --- | --- | --- | --- |
| `HOTKEY` | `CommandOrControl+Shift+\` | `endOrStartSession` (§2.2) | (proven: src/main.ts:322; src/settings-config.ts:16) |
| `SCREENSHOT_HOTKEY` | `Alt+Shift+Space` | region screenshot | (proven: src/main.ts:323; src/settings-config.ts:17) |
| `FULL_SCREENSHOT_HOTKEY` | `Alt+Ctrl+Space` | full screenshot | (proven: src/main.ts:324; src/settings-config.ts:17) |
| `STEALTH_HOTKEY` (required) | `Alt+Shift+S` | `toggleStealthMode` | (proven: src/main.ts:325; src/settings-config.ts:18,28) |
| `OVERLAY_TOGGLE_HOTKEY` | `CommandOrControl+\` | `toggleOverlayVisibility` | (proven: src/main.ts:326; src/settings-config.ts:18) |
| `OVERLAY_LEFT/RIGHT/UP/DOWN_HOTKEY` | `CommandOrControl+Left/Right/Up/Down` | move the overlay 40 px | (proven: src/main.ts:327-330; src/settings-config.ts:19-20) |
| `OVERLAY_SCROLL_UP/DOWN_HOTKEY` | `CommandOrControl+Shift+Up/Down` | send `overlay-scroll` with −160 / +160 | (proven: src/main.ts:331-332; tests/application-lifecycle.test.cjs:206-207) |
| `OVERLAY_OPACITY_DOWN/UP_HOTKEY` | `Alt+Shift+-` / `Alt+Shift+=` | opacity −0.1 / +0.1 | (proven: src/main.ts:333-334; src/settings-config.ts:22) |
| `OVERLAY_RESET_HOTKEY` | `Alt+Shift+0` | `resetOverlayLayout` | (proven: src/main.ts:335; src/settings-config.ts:23) |
| `SCREEN_ASSIST_HOTKEY` | `CommandOrControl+Enter` | `askShortcut` (§8) | (proven: src/main.ts:336; src/settings-config.ts:23) |
| `CLEAR_CHAT_HOTKEY` | `CommandOrControl+R` | `clearChatContext` if not busy | (proven: src/main.ts:337; src/settings-config.ts:24) |
| `SETTINGS_HOTKEY` | `CommandOrControl+,` | `openWorkspacePage("settings")` | (proven: src/main.ts:338; tests/application-lifecycle.test.cjs:152-153) |

- `shortcutValue(key)` = `process.env[key]?.trim() ?? default`. An empty string disables the shortcut; only an unset key falls back to the default (proven: src/main.ts:365-367)
- `registerHotkeys()` (startup and rollback) registers each non-empty value. A failure → `sendState("error", "Could not register hotkey ${accelerator}. Close any app using the same shortcut.")`; registration continues, so the last failure's message wins (proven: src/main.ts:990-1006)
- `registerHotkeys()` sets `stealthShortcutRegistered` to whether `STEALTH_HOTKEY` registered, then calls `refreshTray()` (proven: src/main.ts:1005-1007; tests/application-lifecycle.test.cjs:257-259)
- The error text differs by path: at startup it is `Could not register hotkey ${accelerator}. Close any app using the same shortcut.`; on save it is `Cannot register ${settings[key]}. Choose a different shortcut.` (proven: src/main.ts:463,995)
- Legacy migration: if settings.json lacks `shortcutVersion: "2"`, values equal to the old defaults are rewritten to the new ones on load (proven: src/settings.ts:19-26; src/settings-config.ts:29-35)
- Local shortcuts: both windows listen to `before-input-event` and handle keyDown, not auto-repeat, with at least one of meta/ctrl/alt (proven: src/main.ts:348-350)
- The local key is `"\\"` when `code === "Backslash"`, else `input.key` without an `Arrow` prefix; modifiers are `cmd`, `ctrl`, `alt`, `shift` (proven: src/main.ts:352-353)
- The local accelerator is normalized and compared with each binding (`CommandOrControl` → `cmd` on darwin, `ctrl` elsewhere). A match calls `preventDefault` and the wrapped handler (proven: src/main.ts:354-362; src/settings-config.ts:39-51; tests/application-lifecycle.test.cjs:156-160)

## 14. Overlay window: create, show/hide, move, opacity, reset, scroll, resize, display
- `createOverlay` bounds: width 840, height 140, centered on `selectedDisplay().workArea`, `y = area.y + 32`, constrained to the work area (proven: src/main.ts:606-607,650-651)
- The overlay window is frameless, transparent, always on top, skipTaskbar, not resizable, without shadow, and created hidden (proven: src/main.ts:652-668)
- Overlay flags: content protection `stealth || screenShareProtection`, focusable `!stealth`, click-through `stealth`, hidden in Mission Control `stealth`, native opacity 1, visible on all workspaces and full-screen apps, always-on-top level `screen-saver` (proven: src/main.ts:669-675)
- The overlay denies `window.open` and prevents navigation. On load it sends `overlay-state` (currentState) and `overlay-session`; on close, `overlay = null` (proven: src/main.ts:676-687)
- `constrainOverlay`: width and height ≤ the work area; x/y clamped so the whole panel stays inside, negative origins included (proven: src/overlay-layout.ts:4-12)
- `toggleOverlayVisibility` runs `allowAppUse()` and creates the overlay if needed. Visible → `dismissOverlay` (`overlaySuppressed = true`, hide) (proven: src/main.ts:374-377; tests/application-lifecycle.test.cjs:161-162)
- Hidden → `overlaySuppressed = false`. If the status is `hidden`, it sends `sendState("answer", latestReply)` (label dropped) or `sendState("idle", "", stealth ? "Stealth" : "Ready")`; otherwise it re-sends the current state (proven: src/main.ts:378-382)
- `overlay-dismiss` from the overlay renderer → `dismissOverlay` (proven: src/main.ts:1069)
- `moveOverlay(dx, dy)`: no-op without an overlay. Moves the bounds, then constrains them to the work area of the display matching the **new** bounds (proven: src/main.ts:385-390; tests/application-lifecycle.test.cjs:199-205)
- Opacity: `overlayOpacity = clamp(round2(overlayOpacity + delta), 0.3, 1)`, then `publishOverlayAppearance()`. That sends `overlay-state` with the updated opacity and shortcuts **without** `publishAppState`. Native window opacity stays 1; the renderer composites it (proven: src/main.ts:392-401; tests/application-lifecycle.test.cjs:135,208-209)
- Keyboard opacity changes are transient. Reset and settings save restore the saved `OVERLAY_OPACITY` (proven: src/main.ts:413,477; tests/application-lifecycle.test.cjs:210-211)
- `resetOverlayLayout`: re-centers horizontally on `selectedDisplay().workArea` at `y = area.y + 32`, keeps the size, resets opacity to the default (proven: src/main.ts:408-414; tests/application-lifecycle.test.cjs:210-212)
- `resizeOverlay(h)` from `overlay-height` (finite numbers from the overlay only): `height = min(round(0.55 × workArea.height), max(140, ceil(h)))`, using the work area of the display matching the current bounds; x/y are kept, then constrained (proven: src/main.ts:606-622,1092-1096; tests/application-lifecycle.test.cjs:202-203)
- `selectedDisplay()`: `OVERLAY_DISPLAY === "cursor"` → the display nearest the cursor; otherwise the display whose `String(display.id)` equals the value, else primary. `primary` and unset therefore both mean primary (proven: src/main.ts:628-632)
- The value is an Electron **display id**, not an index. `availableDisplays()` returns `{id: String(display.id), label: display.label || "Display ${id}"}`, and validation only enforces `^(primary|cursor|[0-9]+)$` (proven: src/main.ts:624-626; src/settings-config.ts:68)

## 15. Workspace window and page routing
- `openApplication` is a no-op in stealth. It creates the window once: 1120×780, minimum 900×650, title `Meeting Copilot`, `hiddenInset` title bar **[mac-flavoured]**, background `#262424`, sandboxed preload (proven: src/main.ts:203-210)
- The workspace gets content protection = `screenShareProtection`, denies `window.open`, prevents navigation and attaches local shortcuts. On load it publishes the pending page; on close, `mainWindow = null`; on focus, `refreshPermissions` (proven: src/main.ts:211-218)
- Each `openApplication` call then restores the window if minimized, calls `show()` and `focus()` (proven: src/main.ts:220-222; tests/application-lifecycle.test.cjs:373-378)
- `openWorkspacePage(page)`: no-op in stealth. Sets `pendingWorkspacePage`, opens the app. If the window already existed and is not loading, it sends `app-open-page` immediately; otherwise on `did-finish-load` (proven: src/main.ts:225-237; tests/application-lifecycle.test.cjs:152-153)

## 16. IPC channels
- Workspace `authorize(event, allowLocked = false)`: a sender other than the workspace main frame → `Unauthorized window.`. Unless `allowLocked`, `!allowAppUse()` → `Complete macOS permission setup before using Meeting Copilot.` (proven: src/main.ts:432-435; tests/application-lifecycle.test.cjs:139,383-388)

| Channel (kind) | Args / validation | Returns | Errors (verbatim) | Tag |
| --- | --- | --- | --- | --- |
| `app-state` (handle, locked ok) | none | `appState()` | `Unauthorized window.` | (proven: src/main.ts:436) |
| `app-action` (handle) | `stealth`, `screen-share-protection` (before the busy check); when busy, others return; `widget`, `capture`, `pause`, `end`, `screenshot`, `full-screenshot`, `improve-solution` | `undefined`, then `publishAppState()` | `Unknown action.`; stealth errors §11; `Ask for a solution first.` and runChat errors | (proven: src/main.ts:437-451; tests/application-lifecycle.test.cjs:166) |
| `app-save-settings` (handle) | settings object | `publicSettings()` | §12 list | (proven: src/main.ts:452-486) |
| `app-chat` (handle) | `question` boundedText 4000 (optional if `useScreen === true` or a session is open), `useScreen === true`, `smart === true` | `boolean` (`false` = busy or cancelled) | `Question must contain …`; `Complete macOS permission setup before asking AI.`; `Wait for the current action to finish.`; `Add your AI provider key in Settings.`; `The provider did not return a response.`; provider/capture errors | (proven: src/main.ts:487-490) |
| `app-screen-context` (handle) | boolean | `undefined` | `Invalid screen setting.` | (proven: src/main.ts:491) |
| `app-chat-cancel` (handle) | none | `undefined` | — | (proven: src/main.ts:492) |
| `app-chat-clear` (handle) | none | `undefined` | `Wait for the current action to finish.` | (proven: src/main.ts:493-496) |
| `app-permissions` (handle, locked ok) | none | snapshot after refresh | — | (proven: src/main.ts:497-501; tests/application-lifecycle.test.cjs:388-389) |
| `app-permission-request` (handle, locked ok) | `screen`, `microphone`, `speech` | snapshot | `Unknown permission.` | (proven: src/main.ts:502-507; src/permissions.ts:60-72) |
| `app-permission-complete` (handle, locked ok) | none | snapshot | `Approve the required macOS permissions before continuing.` | (proven: src/main.ts:508-513; src/permissions.ts:73-78) |
| `app-request-microphone` (handle, locked ok) | none | `boolean` mic granted | — | (proven: src/main.ts:514-519) |
| `app-mode-list` (handle) | none | `modes.list()` | — | (proven: src/main.ts:520) |
| `app-mode-update` (handle) | `choose`, `save`, `delete`, plus id/title/instructions/references | `modes.list()`, then `overlay-session` | `Unknown mode action.`, `Unknown meeting mode.`, `Only custom modes can be edited.`, `Invalid mode reference files.`, `Mode name must contain between 1 and 60 characters.`, `Mode instructions must contain at most 8000 characters.`, `Only custom modes can be deleted.` | (proven: src/main.ts:521-529; src/meeting-modes.ts:169-198) |
| `app-history-list` (handle) | query boundedText 300, optional | `MeetingListItem[]`, newest first | `Search must contain at most 300 characters.` | (proven: src/main.ts:530-533; src/meeting-history.ts:76-94) |
| `app-history-get` (handle) | UUID | `Meeting` | `Invalid meeting identifier.`, `Meeting is no longer in history.` | (proven: src/main.ts:534; src/meeting-history.ts:37-62) |
| `app-history-edit` (handle) | id, title (1..160), notes (≤120000) | `Meeting` | `Wait for the current action to finish.`, `Title must contain between 1 and 160 characters.`, `Notes must contain at most 120000 characters.` | (proven: src/main.ts:535-539; src/meeting-history.ts:64-70) |
| `app-history-delete` (handle) | id | `undefined` | busy error, `Invalid meeting identifier.` | (proven: src/main.ts:540-544) |
| `app-history-export` (handle) | id, `copy === true` → clipboard | `true`; save dialog cancelled → `false` | id errors | (proven: src/main.ts:545-560) |
| `app-history-notes` (handle) | id | `Meeting` | `Wait for the current action to finish.`, `Add your AI provider key in Settings.`, `The provider did not return notes.` | (proven: src/main.ts:561-571) |
| `app-history-ask` (handle) | id or `null`, question (1..4000), query (≤300) | answer `string` | as above, plus `No matching meetings.` | (proven: src/main.ts:572-586) |
| `app-context-list` (handle) | none | file list | — | (proven: src/main.ts:587) |
| `app-context-text-get` (handle) | none | string | — | (proven: src/main.ts:588) |
| `app-context-text-save` (handle) | string | the text | `Invalid context text.`, `Context exceeds 120,000 characters. Remove documents or shorten the text before saving.` | (proven: src/main.ts:589; src/context-files.ts:25-37) |
| `app-context-add` (handle) | none (open dialog `Add meeting context`) | file list | `Turn off stealth mode before importing documents.` | (proven: src/main.ts:590; src/context-files.ts:38-62) |
| `app-context-remove` (handle) | string id | file list | `Invalid file.` | (proven: src/main.ts:591) |
| `overlay-dismiss` (on) | sender must be the overlay, otherwise ignored silently | — | — | (proven: src/main.ts:1069) |
| `overlay-action` (handle) | `dashboard`, `screen-share-protection`, `settings`/`history`/`modes`, `mode` (`question` = mode id; sends `app-mode-changed`), `screen-context` (`useScreen`), `new-chat`, `stop-chat`, `improve-solution`, `chat`, `audio`, `end`; every action → `undefined` in stealth | `boolean` for `chat`/`improve-solution`, else `undefined` | `Unauthorized window.`, `Complete macOS permission setup before using the overlay.`, `Unknown overlay action.`, plus inner errors | (proven: src/main.ts:1070-1091; tests/application-lifecycle.test.cjs:239,345,396) |
| `overlay-height` (on) | finite number, sender must be the overlay | — | ignored silently | (proven: src/main.ts:1092-1096) |

Main → renderer events:
- Overlay: `overlay-state`, `overlay-session`, `overlay-ask-shortcut`, `overlay-focus-composer`, `overlay-new-chat`, `overlay-scroll` (proven: src/main.ts:127,195,243,252,858,331; src/preload.ts:6-29)
- Workspace: `app-state`, `app-open-page`, `app-ask-shortcut`, `app-new-chat`, `app-history-changed`, `app-mode-changed` (proven: src/main.ts:190,227,245,857,98,1079)

## 17. macOS-only behaviour the Windows port must replace
| Item | Original | Tag |
| --- | --- | --- |
| Permission gate | `supported` only on darwin; macOS TCC for screen/mic/speech and `x-apple.systempreferences:` panes | (proven: src/main.ts:1026-1041) |
| Stealth | throws off darwin; uses dock, activation policy, Mission Control | (proven: src/main.ts:268,278-285,292-305) |
| Auto-launch | `setLoginItemSettings` on darwin only | (proven: src/main.ts:478) |
| Mic pre-check | `systemPreferences.getMediaAccessStatus` on darwin only | (proven: src/main.ts:812-815) |
| Dock at startup | darwin only | (proven: src/main.ts:1047-1051) |
| Screenshots | `/usr/sbin/screencapture` for region and primary display | (proven: src/screenshot.ts:7-46) |
| Tray title `●`, template icon, `Option+` labels, `hiddenInset` | menu-bar specifics | (proven: src/main.ts:141,155,208,602) |
| Error strings mentioning macOS/Mac | e.g. `Allow Screen Recording in macOS System Settings.`, `macOS credential encryption is unavailable. Settings were not saved.` | (proven: src/main.ts:644; src/settings.ts:50) |

## 18. Quirks / likely bugs / races
- The record hotkey can never resume a paused session; it ends it. `app-action "capture"` ends a running session, while overlay `audio` pauses it. That gives three different meanings for "toggle" (proven: src/main.ts:800-803,797,1088)
- Ending a session holds `busy` through `generateMeetingNotes`. Every other action is ignored, and the overlay still shows `Listening…` until the notes return (inferred: src/main.ts:745,748 — archive awaited before showStoppedRecording)
- `endPausedSession` never updates overlay state, and its errors (e.g. a `history.add` disk error) are not shown on the overlay (proven: src/main.ts:754-759)
- Stop and end requests (tray `Stop listening`, HOTKEY) are dropped silently while a chat or screenshot is running, because of `busy` (proven: src/main.ts:739,808)
- The clip/`SystemAudioCapture` branch is dead code: `supportsLive` is always true for the providers that exist (inferred: src/transcription/config.ts:24-37 — only "live"/"rotating" modes are returned)
- Starting a new session silently wipes `conversation` and `latestReply` (`beginSession`) without sending `app-new-chat`/`overlay-new-chat` (proven: src/main.ts:82-89)
- After a session ends, its transcript stays visible and the conversation survives, but chats no longer receive any transcript (`sessionStartedAt === null`) (proven: src/main.ts:93-95,909)
- A flush timeout during `runChat` makes the live session stop itself without `onUnexpectedExit`. Main then sees "Paused" with a stale `pausedTranscript`, and a resume overwrites `liveTranscript` with it, losing that segment's text (inferred: src/live-session.ts:96-101; src/main.ts:778 — no pausedTranscript update on that path)
- If a transcript arrives during a failed start of a **new** session, `liveTranscript` keeps it, but no session opens, so it is never archived. On a failed resume the session stays open and the text is archived at end (proven: src/main.ts:784-787; tests/application-lifecycle.test.cjs:369-372)
- Quit saves the transcript with no flush, no notes and un-awaited disposal (proven: src/main.ts:1110-1124)
- `OVERLAY_DISPLAY` holds Electron display ids, not indices. When it is unset (settings never saved), the overlay goes to the primary display but screen-assist captures the cursor's display (proven: src/main.ts:629-631,636)
- Full-screen screenshots always capture the primary/main display and ignore `OVERLAY_DISPLAY`, unlike screen-assist (proven: src/screenshot.ts:33; src/main.ts:636-637)
- The listening hint shows raw accelerators such as `Press CommandOrControl+Shift+\ to end the session.`; `displayHotkey` only maps `Alt+` (inferred: src/main.ts:141,150 — default HOTKEY contains `CommandOrControl`)
- Four different "missing key" strings, each from a different path: `Add your API keys in Settings to get started.` (app state); `Add your transcription API key in Settings.` (record); `Add your AI provider key in Settings.` (chat/history); `Add your API keys in Meeting Copilot → Settings to get started.` (screenshots) (proven: src/main.ts:177,811,842,982)
- Settings save: `stealthShortcutRegistered = true` is set unconditionally. The env rollback is effectively a no-op because env changes only after a successful write. Settings persist even when the agent or transcription reset fails (inferred: src/main.ts:466-474; src/settings.ts:58 — env written last)
- A failed save can also trigger startup-style `Could not register hotkey …` overlay errors if re-registering the old set fails (inferred: src/main.ts:472,993-996 — rollback calls registerHotkeys)
- Local shortcut matching uses `input.key`, so Space-based defaults (`input.key` is `" "`) and Shift+punctuation (`Alt+Shift+=` yields `+`, which `normalizeShortcut` splits on) probably never match locally (inferred: src/main.ts:352-354; src/settings-config.ts:40 — split on "+")
- Every non-hidden `sendState` re-shows the overlay unless the user dismissed it. A status change, error or stream chunk pops it up again after a programmatic hide (proven: src/main.ts:135)
- Re-opening the overlay with a reply re-sends `answer` without the `Ask AI` label (proven: src/main.ts:380)
- Screenshot answers are not cancellable, bypass `chatActive`, overwrite the clipboard every time, and are recorded with the same question text for region and full (proven: src/main.ts:931-969)
- A cancelled region selection gives no feedback and leaves the previous state (proven: src/main.ts:950-953)
- `app-history-ask`/`app-history-notes` hold `busy` with no cancellation path, and `cancelChat` only aborts `runChat` (proven: src/main.ts:565-586,879-882)
- `void refreshPermissions()` at startup races `warmAgent`. With macOS speech, `ready` is false at that point, so warm-up is skipped (inferred: src/main.ts:1044,1098; src/permissions.ts:34 — speech starts "unknown")
- `toggleCapture`, `runChat` and `runScreenshot` all `await refreshPermissions()` first. On macOS with speech this spawns a helper (up to 180 s timeout) before acting on a hotkey (inferred: src/main.ts:806,892,935; src/permissions.ts:27 — timeout 180_000)
- `contextStartsAt` is a char offset into `liveTranscript`. Any path that shortens `liveTranscript` (the stale-resume case above) makes later chat context empty or wrong (inferred: src/main.ts:854,909 — slice by stored offset)
- `app-action "pause"` with no session still takes `busy`, re-sends the stopped state and writes `pausedTranscript` (inferred: src/main.ts:444,738-748 — no session guard)
