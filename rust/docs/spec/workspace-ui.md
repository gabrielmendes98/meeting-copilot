# Workspace window UI spec (main application window)
Sources: `src/application/{index.html,app.js,workflows.js,permissions.js,app.css}`, `src/application-preload.ts`, the `app-*` IPC handlers in `src/main.ts` (plus `settings-config.ts`, `settings.ts`, `meeting-history.ts`, `meeting-modes.ts`, `context-files.ts`, `permissions.ts` where they decide a UI result); tests `tests/{application,application-lifecycle,context-ui,history-ui,model-selection-ui,modes-ui,permissions-ui,transcript-ui}.test.cjs`.
Recorded 2026-11-28 from branch rust-app.

Paths are relative to `D:\meeting-copilot`. The overlay window is specified in `overlay.md`. "Notice" means the `#notice` toast (section 2).

## 1. Window, boot and state

| Property | Value | Evidence |
|---|---|---|
| Native window | 1120x780, min 900x650, title `Meeting Copilot`, `titleBarStyle: "hiddenInset"`, background `#262424`, preload `application-preload.js`, contextIsolation, sandbox | (proven: src/main.ts:205-210) |
| Lockdown | new windows denied, `will-navigate` prevented, CSP `default-src 'self'; style-src 'self'; script-src 'self'` | (proven: src/main.ts:212-213; src/application/index.html:6) |
| Document title | `Meeting Copilot` | (proven: src/application/index.html:7) |
| Close | only drops the reference; the tray and session stay alive; reopen via tray, `activate`, second instance | (proven: src/main.ts:217, 1015-1017, 1107-1108) |
| Focus | every window focus re-runs the permission refresh | (proven: src/main.ts:218) |
| Script order | `app.js`, then `permissions.js`, then `workflows.js`; the later two use app.js globals `$`, `api`, `notify`, `showPage`, `shortcut`, `renderFiles` | (proven: src/application/index.html:171-173) |
| Root regions | `#permission-onboarding` and `#workspace-shell` (which starts `hidden inert`) | (proven: src/application/index.html:11, 25) |
| Theme | dark only (`color-scheme:dark`), base 14px; font stack `-apple-system,BlinkMacSystemFont,"SF Pro Text","Segoe UI",sans-serif` | (proven: src/application/app.css:1) |

- Startup makes four `app-state` invokes (app.js `initialize`, permissions.js, and two in workflows.js); a port can fetch once and fan out. (proven: src/application/app.js:243; src/application/permissions.js:44; src/application/workflows.js:377-379)
- Each `app-state` push reaches three listeners in order: `render` plus lazy data load, `renderPermissions`, and `renderWorkflows` plus lazy mode load. (proven: src/application/app.js:238-241; src/application/permissions.js:43; src/application/workflows.js:361)
- The context library (files plus direct text) loads once, guarded by loaded/loading flags, and only after `permissions.ready`. The flag is set even if a load fails, so there is no retry. (proven: src/application/app.js:223-237; tests/transcript-ui.test.cjs:124-136)
- The mode catalogue loads once, after `permissions.ready`. (proven: src/application/workflows.js:354-360; tests/modes-ui.test.cjs:41-47)
- `populateSettings` runs only at init and after a successful save; it is not called on state pushes. (proven: src/application/app.js:219, 243)
- Main pushes state on every busy change, transcript change and overlay `sendState`, among others. (proven: src/main.ts:77-79, 122-127, 184-192)
- State fields the UI reads (`appState()`): `permissions`, `overlay{status,text,label}`, `latestReply`, `transcript`, `busy`, `listening`, `sessionStartedAt`, `conversation[{question,answer}]`, `useScreenContext`, `chatActive`, `displays[{id,label}]`, `languages`, `live`, `settings`, `configurationError`, `screenShareProtection` (= stealth OR flag), `stealth`, `stealthAvailable`. (proven: src/main.ts:171-182)
- `configurationError` = startup error, or `Add your API keys in Settings to get started.` when keys are missing, or a thrown config message. (proven: src/main.ts:172-178)
- Startup errors: `Saved meeting modes could not be loaded.` and `Saved settings could not be loaded. Review and save your settings again.` (proven: src/main.ts:1023-1024)
- `live` is `transcription.supportsLive` (mode != `clip`). It is false only if reading the transcription config throws. (proven: src/main.ts:173-178; src/transcription/service.ts:19-21)

## 2. Shell: sidebar, title bar, notice

| Order | Element | Label (verbatim) | Title bar text | Evidence |
|---|---|---|---|---|
| 1 | `button.nav-button[data-page=meeting]`, active and `aria-current=page` in HTML | `◉` `Meeting` | `Meeting` | (proven: src/application/index.html:29) |
| 2 | `[data-page=transcript]` | `✎` `Transcript` | `Transcript` | (proven: src/application/index.html:30) |
| 3 | `[data-page=history]` | `◷` `History` | `History` | (proven: src/application/index.html:31) |
| 4 | `[data-page=context]` + `span.count#context-count` (initial `0`) | `▤` `Context library` | `Context library` | (proven: src/application/index.html:32) |
| - | `div.nav-label` | `PERSONALIZE` | - | (proven: src/application/index.html:33) |
| 5 | `[data-page=modes]` | `▦` `Modes` | `Modes` | (proven: src/application/index.html:34) |
| 6 | `[data-page=settings]` | `⚙` `Settings` | `Settings` | (proven: src/application/index.html:35) |

- The nav has `aria-label="Main navigation"`; glyph spans are `aria-hidden`. (proven: src/application/index.html:28-35)
- `showPage(page)` sets `#workspace-title` from the map (unknown page gives `Meeting Copilot`), shows only `#page-<page>`, moves the `active` class and `aria-current`, and scrolls `main` to the top. (proven: src/application/app.js:65-74)
- Any `[data-page]` element calls `showPage`, including the History back arrow. `[data-open-settings]` opens Settings. (proven: src/application/app.js:182-183; src/application/index.html:74)
- Brand: icon, `Meeting Copilot`, then small `Your personal copilot`. (proven: src/application/index.html:27)
- Sidebar footer: `#sidebar-dot`, `#sidebar-status` (initial `Ready when you are`), small `Available from your menu bar, too.` (proven: src/application/index.html:37)
- `#sidebar-status` precedence: busy gives `Copilot is working`; listening and live give `Listening to your meeting`; listening and not live give `Recording your meeting`; else `Ready when you are`. (proven: src/application/app.js:130)
- When listening, the `listening` class is set on `body` and `#sidebar-dot`: the dot turns `#eaac71` (else `#9cba9c`) and the waveform pulses unless reduced motion. (proven: src/application/app.js:128-129; src/application/app.css:3, 5, 12)
- Title bar: `#workspace-title` (initial `Meeting`) on the left; app icon and `Meeting Copilot` on the right; sticky, 60px. (proven: src/application/index.html:40; src/application/app.css:4)
- Layout CSS with behavioural effect: disabled buttons at opacity .45; `[hidden]` forced `display:none`; sidebar 224px (195px under 1000px wide); `.transcript-body` (Transcript page, meeting detail) scrolls inside `max-height:min(60vh,560px)`; `.conversation` scrolls at 260px; the settings save bar and the mode-editor actions are sticky at the bottom. (proven: src/application/app.css:2-3, 8-9, 12, 14)
- Notice: `notify(msg, error)` sets the text, toggles `.error` and shows it. It hides after 4000 ms (9000 ms for errors), and each call restarts the timer. (proven: src/application/app.js:58-64)
- Error text: workflows.js and permissions.js strip the prefix `Error invoking remote method '<channel>': Error: `. app.js handlers pass `error.message` raw. (proven: src/application/workflows.js:15; src/application/permissions.js:28; src/application/app.js:178, 184, 190, 207, 220, 229)
- Main authorization: a call from any other sender throws `Unauthorized window.` Every handler except `app-state` and the four permission handlers also needs permissions ready, otherwise it throws `Complete macOS permission setup before using Meeting Copilot.` and refocuses setup. (proven: src/main.ts:423-435; tests/application-lifecycle.test.cjs:139, 383-389)

## 3. Permission onboarding (`#permission-onboarding`)

| Element | Text (verbatim) | Evidence |
|---|---|---|
| `img.onboarding-mark` 52x52 | alt `Meeting Copilot` | (proven: src/application/index.html:12) |
| `.onboarding-step` | `WELCOME TO MEETING COPILOT` + span `01 / 01` | (proven: src/application/index.html:13) |
| `h1#onboarding-title` | `A little setup.`, line break, `A lot more context.` | (proven: src/application/index.html:14) |
| description | `Give Meeting Copilot access to your screen and audio so it can help in the moment. Approve each permission to get started.` | (proven: src/application/index.html:15) |
| row screen | icon `▣`, h2 `Screen & system audio`, p `Understand your screen and hear the conversation.`, `#permission-screen-status` `Checking access…`, `button#permission-screen[data-permission=screen]` `Allow access` | (proven: src/application/index.html:17) |
| row microphone | icon `♩`, `Microphone`, `Include your voice when you choose microphone audio.`, `#permission-microphone-status`, `#permission-microphone` | (proven: src/application/index.html:18) |
| row speech `#permission-speech-row` | icon `≋`, `Speech Recognition`, `Transcribe on-device with Meeting Copilot Speech.`, `#permission-speech-status`, `#permission-speech` | (proven: src/application/index.html:19) |
| `p#onboarding-message` role=status | initial `Checking macOS permissions…` | (proven: src/application/index.html:21) |
| footer | `button#permission-refresh` `Check again`; `button#permission-continue` `Continue →` (disabled in HTML) | (proven: src/application/index.html:22) |
| footnote | `Nothing is recorded during setup. If macOS asks you to quit and reopen, restart the app, then check again. Already enabled after an update? Remove only Meeting Copilot from Screen & System Audio Recording, add the copy in Applications again, then choose Quit & Reopen.` | (proven: src/application/index.html:23) |

| Status value | Status label | Button text | Evidence |
|---|---|---|---|
| `granted` | `Allowed` | `✓ Allowed` | (proven: src/application/permissions.js:4, 16) |
| `denied` | `Access denied · enable in System Settings` | `Open Settings ↗` | (proven: src/application/permissions.js:4, 16; tests/permissions-ui.test.cjs:32) |
| `restricted` | `Restricted by macOS` | `Open Settings ↗` | (proven: src/application/permissions.js:4, 16) |
| `not-determined` | `Permission needed` | `Allow access` | (proven: src/application/permissions.js:4, 16) |
| `unknown` / other | `Could not verify access` | `Allow access` | (proven: src/application/permissions.js:4, 15-16) |

- Onboarding shows when `!ready`; the shell is hidden and `inert` until ready. (proven: src/application/permissions.js:8-10; tests/permissions-ui.test.cjs:28-29, 42-43)
- The speech row shows only if `required` includes `speech`, which is when the STT provider resolves to `macos`. (proven: src/application/permissions.js:11; src/permissions.ts:45; src/main.ts:1029)
- Each permission button is disabled when granted, while an operation runs, or while main is checking. (proven: src/application/permissions.js:17; tests/permissions-ui.test.cjs:31)
- `Check again` is disabled while working or checking. `Continue →` is disabled unless `granted` and not working or checking. (proven: src/application/permissions.js:19-20; tests/permissions-ui.test.cjs:30, 37, 46)
- `#onboarding-message` precedence: `value.error`; else while working or checking `Checking macOS permissions…`; else when granted `You’re all set. Your copilot is ready.`; else `Approve each permission in macOS. Come back here and check again after changing access.` (proven: src/application/permissions.js:21)
- `run(op)` sets `working` and re-renders. On failure it stores the stripped message as `current.error`, or writes it straight to the message if no state exists yet. (proven: src/application/permissions.js:23-33)
- Permission button → `requestPermission(kind)`. In main: already granted does nothing; denied or restricted opens the System Settings pane; speech runs the helper request; screen and mic run the OS prompt. Then it refreshes. A bad kind throws `Unknown permission.` (proven: src/application/permissions.js:34; src/permissions.ts:60-72; src/main.ts:1030-1041)
- `Check again` → `permissions()`, which refreshes and returns a snapshot. (proven: src/application/permissions.js:35; src/main.ts:497-501)
- `Continue →` → `completePermissions()`. Main throws `Approve the required macOS permissions before continuing.` unless granted, otherwise persists `{completed:true}`. When the result is `ready` the page runs `window.location.reload()`. (proven: src/application/permissions.js:36-42; src/permissions.ts:73-78; tests/permissions-ui.test.cjs:39-43)
- OS grants alone never unlock; the Continue step is required (`ready = granted && completed`). (proven: src/permissions.ts:48; tests/permissions-ui.test.cjs:38)
- A later revocation re-locks on the next state push. (proven: tests/permissions-ui.test.cjs:44-46)
- If the initial `getState` fails, the message is `Could not check permissions. Reopen Meeting Copilot to retry.` (proven: src/application/permissions.js:44-46)
- A speech status read failure gives `Could not check Speech Recognition. Rebuild the speech helper, then check again.` (proven: src/permissions.ts:55-56)
- Off macOS the gate is unsupported: `granted` and `ready` are true, so onboarding never shows. (proven: src/permissions.ts:47-48; src/main.ts:1026-1027)

## 4. Meeting page (`#page-meeting`)

| Control | Type | Text / attributes (verbatim) | Evidence |
|---|---|---|---|
| `#configuration-banner` + `#configuration-message` | div.banner (hidden) | button `[data-open-settings]` `Open settings →`; hidden = `!configurationError` | (proven: src/application/index.html:43; src/application/app.js:149-150) |
| heading | eyebrow, h1, p | `YOUR COPILOT, IN THE MOMENT` / `What’s on your mind?` / `Ask anything. Your screen and conversation add the context.` | (proven: src/application/index.html:45) |
| `#open-widget` | button `[data-action=widget]` | `Open floating widget ` + kbd `⌘ \` (static text) | (proven: src/application/index.html:45) |
| `#session-title` / `#session-description` | h2 / p | initial `Ready for your next meeting` / `Capture the conversation from your meeting app.` | (proven: src/application/index.html:47) |
| `#session-clock` | output (hidden) | `MM:SS` | (proven: src/application/index.html:48) |
| `#pause-session` | button `[data-action=pause]` (hidden) | `Pause audio` | (proven: src/application/index.html:48) |
| `#capture` | button.primary `[data-action=capture]` | `Listen ` + `kbd#record-shortcut` | (proven: src/application/index.html:49) |
| `#clear-chat` | button | `New chat ` + `kbd#new-chat-shortcut` | (proven: src/application/index.html:52) |
| `#meeting-mode` | select in label `Mode` | options from modes | (proven: src/application/index.html:53) |
| `#new-mode` / `#edit-mode` | buttons | `New mode` / `Edit mode` (hidden in HTML) | (proven: src/application/index.html:53) |
| `#conversation` | ol, `aria-label=Conversation`, hidden | turns | (proven: src/application/index.html:54) |
| `#chat-question` | textarea in `form#ask-ai`, label `Your question` | rows 2, maxlength 4000, placeholder `Ask anything about your screen or conversation…` | (proven: src/application/index.html:55-56) |
| `#chat-screen` | checkbox | `Use screen context` | (proven: src/application/index.html:58) |
| `#stop-chat` | button (hidden) | `Stop response` | (proven: src/application/index.html:59) |
| `#submit-chat` | submit | `Ask AI ` + `kbd#ask-shortcut` | (proven: src/application/index.html:60) |
| reply card | h2 `#reply-heading`; `#improve-solution` `[data-action=improve-solution]` (hidden); `#copy-reply` (disabled) | `Your copilot’s response` / `Improve solution` / `Copy response` | (proven: src/application/index.html:64) |
| `#reply` | div.reply.empty | `Your response will appear here and in the floating overlay.` | (proven: src/application/index.html:64) |
| footer | text + 2 buttons | `Something on your screen?`; `Ask from a screenshot ` + `kbd#screenshot-shortcut` (`⌥ ⇧ Space`) `[data-action=screenshot]`; `Full screenshot ` + `kbd#full-screenshot-shortcut` (`⌥ ⌃ Space`) `[data-action=full-screenshot]` | (proven: src/application/index.html:65) |

| Session state | `#session-title` | `#session-description` | `#capture` label | `#pause-session` | Evidence |
|---|---|---|---|---|---|
| listening, live | `Listening to the conversation` | `Ask for help at any point. Listening continues.` | `End session ` | `Pause audio`, action `pause` | (proven: src/application/app.js:131-133; src/application/workflows.js:34-36) |
| listening, not live | `Recording a meeting clip` | `Choose an action to stop and transcribe this clip.` | `Stop recording ` | `Pause audio`, action `pause` | (proven: src/application/app.js:131-133; src/application/workflows.js:34-36) |
| paused (session, not listening) | `Ready for your next meeting` | `Capture the conversation from your meeting app.` | `Resume audio ` | `End session`, action `end` | (proven: src/application/app.js:131-133; src/application/workflows.js:34-36) |
| idle | `Ready for your next meeting` | `Capture the conversation from your meeting app.` | `Listen ` | hidden | (proven: src/application/app.js:131-133; src/application/workflows.js:34) |

- Clock: visible iff `sessionStartedAt`. It shows zero-padded minutes (unbounded, no hours) and seconds, refreshed every 1000 ms and on each state, and it keeps counting while paused. (proven: src/application/workflows.js:17-23, 28, 380)
- `[data-action]` disabled rule: `stealth` uses `!stealthAvailable`; `screen-share-protection` uses `stealth`; every other action uses `busy`. (proven: src/application/app.js:143-146)
- `#improve-solution` is overridden afterwards: disabled when `busy` or the conversation is empty; hidden unless `latestReply` contains a triple-backtick fence. (proven: src/application/app.js:157-158)
- A `[data-action]` click calls `api.action(button.dataset.action)` with the action read at click time, so `#pause-session` sends `pause` or `end`. (proven: src/application/app.js:184; src/application/workflows.js:36)

| `app-action` value | Main behaviour | Evidence |
|---|---|---|
| `stealth` / `screen-share-protection` | toggles, even when busy | (proven: src/main.ts:439-440) |
| any other while busy | silently returns | (proven: src/main.ts:441) |
| `widget` | toggles overlay visibility | (proven: src/main.ts:442, 374-383) |
| `capture` | refreshes permissions; before a start it sends overlay error `Add your transcription API key in Settings.` or (macOS, mic or both) `Allow microphone access in macOS System Settings → Privacy & Security.`; starts listening (`beginSession`), or stops and archives | (proven: src/main.ts:443, 805-838) |
| `pause` | flushes transcript, stops audio, keeps the session | (proven: src/main.ts:444, 738-752) |
| `end` | stop and archive, or archive a paused session | (proven: src/main.ts:445, 754-759) |
| `screenshot` / `full-screenshot` | hides windows, captures, answers, copies the answer to the clipboard, adds turn `Solve the problem in my screenshot`; with no key: overlay error `Add your API keys in Meeting Copilot → Settings to get started.` | (proven: src/main.ts:446-447, 931-988; tests/application-lifecycle.test.cjs:327-339, 364-367) |
| `improve-solution` | throws `Ask for a solution first.` with no conversation; else a fixed improvement prompt, `smart=true`, no screenshot | (proven: src/main.ts:448, 884-888; tests/application-lifecycle.test.cjs:340-353) |
| unknown | throws `Unknown action.` | (proven: src/main.ts:449; tests/application-lifecycle.test.cjs:166) |

- Archiving: a non-empty transcript is saved to history and `app-history-changed` is sent. Notes are then generated if the agent key exists, and `app-history-changed` is sent again. A notes failure leaves notes empty. (proven: src/main.ts:91-108; tests/application-lifecycle.test.cjs:274-277, 312-319)
- Ask submit: an empty trimmed question with screen unchecked and no session just focuses the textarea. Otherwise it calls `api.ask(rawText, screenChecked, false)`. (proven: src/application/workflows.js:54-61)
- After `ask`: the textarea is cleared only if the call returned `true` and the text was not edited meanwhile; errors go to an error notice. (proven: src/application/workflows.js:62-63)
- Main `app-chat` limits the question to 4000 characters. Empty is allowed only with screen or an active session; otherwise it throws `Question must contain between 1 and 4000 characters.` (proven: src/main.ts:487-490; src/meeting-history.ts:16-21)
- `runChat` returns `false` when busy. Cancel sets the overlay to idle `Response stopped.`, restores the previous reply and returns `false`. (proven: src/main.ts:890-893, 917-921; tests/application-lifecycle.test.cjs:287-296)
- `runChat` throws `Complete macOS permission setup before asking AI.`, `Wait for the current action to finish.`, `Add your AI provider key in Settings.` or `The provider did not return a response.` (proven: src/main.ts:840-843, 894-895, 913)
- Screen context capture failure: `Could not read this display. Allow Screen Recording in macOS System Settings.` (proven: src/main.ts:644)
- Conversation keeps at most 16 turns. An empty question is recorded as `Ask about my screen` or `Ask about this session`. (proven: src/main.ts:914)
- `#conversation` is hidden when there are no turns. Each turn is an `li` holding `strong`(question) and `p`(answer), oldest first, rebuilt only when the turns' JSON changes. (proven: src/application/workflows.js:38-51)
- `#chat-screen.checked` mirrors `useScreenContext`. A change calls `setScreenContext(bool)`; main throws `Invalid screen setting.` for a non-boolean. (proven: src/application/workflows.js:29, 65; src/main.ts:845-849)
- `#stop-chat` is visible iff `chatActive` and calls `cancelChat`. `#submit-chat` and `#clear-chat` are disabled while busy. (proven: src/application/workflows.js:30, 37, 66)
- `New chat` → `clearChat`. Main throws `Wait for the current action to finish.` when busy; otherwise it clears the conversation and reply, hides or idles the overlay, and sends `app-new-chat`, which empties `#chat-question`. (proven: src/application/workflows.js:67-68; src/main.ts:851-859)
- `#reply` text: when overlay status is `error`, the overlay text; when busy with overlay text, the overlay text (streaming); else `latestReply`. Empty shows the placeholder with `.empty`. (proven: src/application/app.js:151-154)
- `#reply-heading`: `Something needs attention` on error, `Your copilot is working…` when busy, else `Your copilot’s response`. (proven: src/application/app.js:155)
- `Copy response`: disabled when there is no `latestReply`. It writes `latestReply` and shows `Response copied.`, or the error `Could not copy the response.` (proven: src/application/app.js:156, 185)
- Mode controls (select, `New mode`, `Edit mode` / `Customize mode`): see section 7. (proven: src/application/workflows.js:79-86, 150-170)
- kbd labels map: `record-shortcut`=HOTKEY, `ask-shortcut`=SCREEN_ASSIST_HOTKEY, `new-chat-shortcut`=CLEAR_CHAT_HOTKEY, `screenshot-shortcut`=SCREENSHOT_HOTKEY, `full-screenshot-shortcut`=FULL_SCREENSHOT_HOTKEY, `stealth-shortcut`=STEALTH_HOTKEY. Each is hidden when empty. (proven: src/application/app.js:134-142)
- `shortcut()` replaces `CommandOrControl/CmdOrCtrl/Command/Cmd` with `⌘`, `Control/Ctrl` with `⌃`, `Option/Alt` with `⌥`, `Shift` with `⇧`, and each `+` with a space (case-insensitive). (proven: src/application/app.js:75)

## 5. Transcript page (`#page-transcript`)

- Static text: h1 `Transcript`, subtitle `What the copilot has heard in this meeting.`, card h2 `Live transcript`, `button#copy-transcript` `Copy transcript` (disabled). `#transcript` initially holds the live empty copy below. (proven: src/application/index.html:67-70; tests/transcript-ui.test.cjs:62-71)
- Shown text is `state.transcript.trim()`. When empty: live gives `Start listening from Meeting. Recognized speech will appear here and stay until the next meeting starts.`; not live gives `Cloud transcripts appear when you pause or stop recording.` `.empty` is toggled. (proven: src/application/app.js:111-121; tests/transcript-ui.test.cjs:73-91)
- Auto-scroll to the bottom only if the reader was within 48px of the bottom before the update. (proven: src/application/app.js:115, 122; tests/transcript-ui.test.cjs:97-111)
- Copy is disabled when the shown text is empty. It copies the untrimmed `state.transcript` and shows `Transcript copied.`, or the error `Could not copy the transcript.` (proven: src/application/app.js:123, 186; tests/transcript-ui.test.cjs:92-94, 113-121)
- Source: `pausedTranscript` and the current segment joined by a blank line. Reset when a new session starts; kept after the session ends. (proven: src/main.ts:77-79, 778; tests/application-lifecycle.test.cjs:264-273)

## 6. History page (`#page-history`)

| Control | Type | Text / attributes (verbatim) | Evidence |
|---|---|---|---|
| back | button `[data-page=meeting]` | `←`, `aria-label="Back to meeting"` | (proven: src/application/index.html:74) |
| `#meeting-search` | input type=search in `form#history-search-form` | sr-only label `Ask or search saved meetings`; maxlength 300; autocomplete off; placeholder `Ask or search anything` | (proven: src/application/index.html:75) |
| `#history-open-result` | submit (disabled) | `⌕`, `aria-label="Open first matching meeting"` | (proven: src/application/index.html:76) |
| `#history-ask-query` | button (hidden) | `✧` + `strong#history-ask-query-label` + kbd `Ask AI` | (proven: src/application/index.html:78) |
| `#history-scope` | p (hidden) | `Ask AI uses up to eight recent saved meetings. Search below filters titles, notes, and transcripts.` | (proven: src/application/index.html:79) |
| `#history-answer` | pre, role=status (hidden) | answer text | (proven: src/application/index.html:80) |
| list heading | h1 + `#history-refresh` | `Saved sessions`; `↻`, `aria-label="Refresh saved sessions"` | (proven: src/application/index.html:81) |
| `#history-results-status` | p, role=status (hidden) | errors | (proven: src/application/index.html:82) |
| `#meeting-list` | ul, `aria-label="Saved meetings"` | rows | (proven: src/application/index.html:83) |
| footer | span + `#history-new-chat` | `Saved on this Mac`; `New chat ` + `kbd#history-new-chat-shortcut` | (proven: src/application/index.html:84) |
| `#history-question-panel` | details | summary `Ask a specific question or ask about a selected meeting` | (proven: src/application/index.html:86) |
| `#history-question` / `#submit-history-question` | input (required, maxlength 4000) / submit | label `Your question`; placeholder `Which decisions are still open?`; button `Ask matches` | (proven: src/application/index.html:87-89) |
| `form#meeting-detail` (hidden) | `#meeting-title` input (required, maxlength 160) in label `Title`; `#meeting-notes` textarea (maxlength 120000, rows 9) in label `Notes` | | (proven: src/application/index.html:92-94) |
| detail buttons | submit + buttons | `Save changes`, `Generate notes`, `Export Markdown`, `Copy Markdown`, `Copy transcript`, `Ask about this meeting`, `Delete` (ids `save-meeting`, `generate-notes`, `export-meeting`, `copy-meeting`, `copy-meeting-transcript`, `ask-this-meeting`, `delete-meeting`) | (proven: src/application/index.html:96-101) |
| detail transcript | h2 + pre | `Transcript`; `#meeting-transcript` | (proven: src/application/index.html:103) |

- List reloads on: History nav click, `↻`, `app-open-page` `history`, `app-history-changed`, search input (160 ms debounce), and after edit, notes or delete. (proven: src/application/workflows.js:75, 278, 291, 293-294, 334, 353)
- Each load is versioned; a stale response is dropped. (proven: src/application/workflows.js:220, 224; tests/history-ui.test.cjs:67-75)
- Main search: every whitespace-separated term must appear (locale lower-case) in title, notes or transcript. Results are sorted newest `startedAt` first; unreadable files are skipped. A query over 300 characters throws `Search must contain at most 300 characters.` (proven: src/meeting-history.ts:16-21, 76-94; src/main.ts:530-533)
- Row = `button.history-item` (title, opens the meeting) + span `toLocaleString(startedAt)` followed by ` · Notes` or ` · Transcript` + `small.history-duration` `<max(1, round(minutes))> min`. (proven: src/application/workflows.js:228-241)
- Empty list: a non-empty raw query gives `No sessions match that search.`; otherwise `No sessions yet. Completed meetings with speech will appear here.` (proven: src/application/workflows.js:243-248; tests/history-ui.test.cjs:47, 83)
- `#history-open-result` is disabled when there are no items. (proven: src/application/workflows.js:226)
- Load failure: clears `listedMeetings`, disables open-result, shows `Could not load saved sessions. Refresh to try again.` and an error notice. Old rows are not cleared. (proven: src/application/workflows.js:250-257)
- New meeting title is `Meeting · <date medium, time short>`. (proven: src/meeting-history.ts:47)
- Search input: invalidates the pending search and empties the list cache; disables open-result; shows ask-query and scope iff the trimmed query is non-empty, labelled `Ask “<trimmed>”` (curly quotes); invalidates and hides any pending answer. (proven: src/application/workflows.js:281-292; tests/history-ui.test.cjs:44-48)
- Enter (form submit) opens `listedMeetings[0]`, but only after the current results arrive. (proven: src/application/workflows.js:295-298; tests/history-ui.test.cjs:52-60)
- `#history-ask-query` click → `askHistory(null, "", rawSearch)`. Filter `""` means main uses the 8 most recent meetings whatever the search. (proven: src/application/workflows.js:299; src/main.ts:576; tests/history-ui.test.cjs:49-51)
- `Ask matches` submit → `askHistory(null)`: filter = search text, prompt = `#history-question`, falling back to the search text. (proven: src/application/workflows.js:338, 350)
- `Ask about this meeting` → `askHistory(meeting.id)`. (proven: src/application/workflows.js:351)
- An empty prompt opens the details panel and focuses `#history-question`, with no call. (proven: src/application/workflows.js:340)
- Answer output: shows `Thinking…`, then the answer or `The provider returned no answer.` On error it hides and notifies. Stale answers are dropped. (proven: src/application/workflows.js:341-348; tests/history-ui.test.cjs:76-82)
- Main `app-history-ask`: checks agent readiness (busy or missing key); question 1-4000 characters; throws `No matching meetings.` when none match; keeps transcript/notes up to 75,000/20,000 characters for one meeting, 7,000/2,000 each for several; excludes the context library (`archive:true`); sets busy. (proven: src/main.ts:572-586; src/agent.ts:105)
- `#history-ask-query` and `#history-new-chat` are disabled while busy. `New chat` → `clearChat`, then `showPage("meeting")`, then focus `#chat-question`. (proven: src/application/workflows.js:31-32, 300-303; tests/history-ui.test.cjs:63-64)
- `#history-new-chat-shortcut` shows the formatted CLEAR_CHAT_HOTKEY and is never hidden. (proven: src/application/workflows.js:33)
- Opening a row: versioned `getMeeting` fills the title, notes and `#meeting-transcript`, then unhides the detail. Errors: `Meeting is no longer in history.` and `Invalid meeting identifier.` (proven: src/application/workflows.js:260-274; src/meeting-history.ts:37-61)
- `Save changes` → `editMeeting(id, title, notes)`. On success the detail is refreshed if it still shows that meeting, the list reloads, and no notice is shown. (proven: src/application/workflows.js:276-279, 304-309)
- `Save changes` errors: `Wait for the current action to finish.`, `Title must contain between 1 and 160 characters.`, `Notes must contain at most 120000 characters.` (proven: src/main.ts:535-539; src/meeting-history.ts:64-70)
- `Generate notes` asks `window.confirm("Replace these notes with a new AI summary?")` only if the notes field is non-empty. Main checks agent readiness, sets busy and throws `The provider did not return notes.`; the result keeps the stored title, replacing any unsaved title edit. (proven: src/application/workflows.js:310-315; src/main.ts:561-571)
- `Export Markdown` → `exportMeeting(id)` opens a save dialog with default `<title>.md`. Characters other than letters, numbers, space and `._-` become spaces, with fallback `Meeting`; filter is `Markdown` (`md`); the file is written 0600. `true` shows `Meeting exported.`; cancel shows nothing. (proven: src/application/workflows.js:316-319; src/main.ts:545-560)
- Markdown layout: `# <title>`, ISO start time, `## Notes`, notes, `## Transcript`, transcript, joined with `\n\n` and ending in `\n\n` (trailing empty element). It uses the stored copy, not unsaved edits. (proven: src/meeting-history.ts:96-99; src/main.ts:547-548)
- `Copy Markdown` → `exportMeeting(id, true)`; main writes the clipboard and the UI shows `Meeting copied as Markdown.` (proven: src/application/workflows.js:320-323; src/main.ts:549-552)
- `Copy transcript` writes the stored transcript with `navigator.clipboard` and shows `Transcript copied.`; a failure shows the raw exception text. (proven: src/application/workflows.js:324-327)
- `Delete` asks `window.confirm("Delete this transcript and its notes from Meeting Copilot?")`, deletes, hides the detail if it was showing that meeting, and reloads. It removes the JSON file permanently and is refused while busy. (proven: src/application/workflows.js:328-336; src/main.ts:540-544; src/meeting-history.ts:72-74)
- Disabled while busy: `save-meeting`, `generate-notes`, `delete-meeting`, `ask-this-meeting`, `submit-history-question`. Export, Copy Markdown and Copy transcript are not disabled. (proven: src/application/workflows.js:37)

## 7. Modes page (`#page-modes`)

| Control | Text / attributes (verbatim) | Evidence |
|---|---|---|
| heading | h1 `Modes`; subtitle `Tailor your copilot with instructions and reference files. Preview a mode, then activate it when you’re ready.` | (proven: src/application/index.html:107) |
| `#create-mode` / `#mode-list` | `＋ New mode` / `aria-label="Mode templates"` | (proven: src/application/index.html:108) |
| `form#mode-editor` (hidden) | `h2#mode-preview-title` (`General`), tag `CUSTOM INSTRUCTIONS`, `p#mode-description`, `p#mode-editor-hint` | (proven: src/application/index.html:108-109) |
| `#mode-name` | label `Mode name`, maxlength 60, required | (proven: src/application/index.html:110) |
| `#mode-instructions` | label `Meeting context`, textarea maxlength 8000, rows 4 | (proven: src/application/index.html:111) |
| `fieldset#mode-references` | legend `Files`; hint `PDF, Word, PowerPoint, text, Markdown, and code · Up to 20 MB each.`; `button#mode-add-files` `＋` `Add reference files` `Click to browse files for this mode.`; `p#mode-import-status` role=status | (proven: src/application/index.html:112) |
| `#mode-all-references` / `#mode-reference-options` | checkbox `Use all documents in the context library` (checked in HTML) / div (hidden) | (proven: src/application/index.html:113-114) |
| actions | `#mode-use-template` `Use this mode` (hidden); submit `Save and activate`; `#cancel-mode` `Cancel`; `#delete-mode` `Delete mode` (hidden) | (proven: src/application/index.html:116) |
| footer | `#mode-active-label` `Using General`; small `Active modes guide your conversations.` | (proven: src/application/index.html:118) |

- Built-in catalogue order (id, title, group, icon): `general` General (no group, `▤`); `interview` Interview (`Looking for work`, `◇`); `behavioral-interview` Behavioral Interview (`Looking for work`, `▱`); `coding-interview` Coding Interview (`Looking for work`, `‹›`); `system-design` System Design (`Looking for work`, `▧`); `case-interview` Case Interview (`Looking for work`, `▥`); `recruiter-screen` Recruiter Screen (`Looking for work`, `☷`); `sales` Sales (`▣`); `recruiting` Recruiting (`▢`); `team-meet` Team Meet (`▰`); `lecture` Lecture (`▯`). All built-ins have `referenceIds: []`. (proven: src/meeting-modes.ts:11, 16, 27, 38, 49, 60, 71, 82, 93, 104, 115, 125)
- Legacy `technical` (`Technical`, no icon) is listed only while selected. Custom modes follow the built-ins in saved order with `builtIn:false`; a saved selection of `meeting` maps to `team-meet`. (proven: src/meeting-modes.ts:127-131, 155-162)
- `#meeting-mode` options follow list order (`title`/`id`), value = `selected`. (proven: src/application/workflows.js:81-83)
- `#edit-mode` is unhidden after load, labelled `Edit mode` for custom and `Customize mode` for built-in. (proven: src/application/workflows.js:84-85; tests/modes-ui.test.cjs:48, 69)
- Mode list: a `div.mode-group` header is inserted when a new non-empty group starts. The first ungrouped mode after a group gets `mode-group-end` (margin-top 12px). (proven: src/application/workflows.js:89-99; src/application/app.css:21)
- Mode button text: `<icon or (builtIn ? "▤" : "◈")>`, two spaces, title, plus `  ✓` when selected. The previewed mode has `.previewing`. Clicking shows Modes and opens the editor. (proven: src/application/workflows.js:93-97)
- `#mode-use-template`: disabled with label `Active` when the previewed mode is selected, else `Use this mode`. `#mode-active-label` shows `Using <title>` (fallback `General`). (proven: src/application/workflows.js:86, 102-104; tests/modes-ui.test.cjs:91-93)

| Editor field | Built-in mode | Custom mode | New mode | Evidence |
|---|---|---|---|---|
| `#mode-preview-title` | title | title | `New mode` | (proven: src/application/workflows.js:110) |
| `#mode-description` | `description` or `Your instructions and reference files, tailored to the conversation.` | same | default text | (proven: src/application/workflows.js:111) |
| `#mode-name` | `<title[0..55]> copy` | title | empty | (proven: src/application/workflows.js:124; tests/modes-ui.test.cjs:51, 72) |
| `#mode-instructions` | instructions | instructions | empty | (proven: src/application/workflows.js:125; tests/modes-ui.test.cjs:52) |
| `#mode-use-template` visible | yes | no | no | (proven: src/application/workflows.js:112) |
| `#delete-mode` visible | no | yes | no | (proven: src/application/workflows.js:126; tests/modes-ui.test.cjs:53, 73) |
| hint | `Use this mode as-is, or save your edited instructions and files as a custom mode.` | `Instructions and selected documents guide AI responses while this mode is active.` | same as custom | (proven: src/application/workflows.js:127-129) |
| all-references checked | false | true iff `referenceIds` undefined | false | (proven: src/application/workflows.js:116; tests/modes-ui.test.cjs:74) |
| save target (`editingMode`) | `null` (new copy) | its id | `null` | (proven: src/application/workflows.js:122-123) |

- On open, the options show `Loading context documents…`, the import status is cleared, Save is disabled until `listContext` resolves, and `#mode-name` gets focus. (proven: src/application/workflows.js:118-121, 131, 148)
- Then one checkbox per available file (label = file name), checked if its id is in `referenceIds`. With no files the text is `Add documents in the Context library to use them here.` Superseded loads are ignored. (proven: src/application/workflows.js:133-147; tests/modes-ui.test.cjs:75)
- The editor opens from: a list click; `Edit mode`/`Customize mode` (selected mode); either New mode button (empty); the Modes nav or `app-open-page` `modes` when the editor is hidden (selected mode). (proven: src/application/workflows.js:76, 97, 167-173)
- Any edit (name, instructions, reference checkbox, all-references, add files) hides `#mode-use-template`. All-references toggles the options' visibility. (proven: src/application/workflows.js:159-166, 177; tests/modes-ui.test.cjs:94-95)
- `Use this mode` → `updateMode("choose", previewId)`. A select change does the same and, on failure, re-renders the old state and notifies. (proven: src/application/workflows.js:150-158; tests/modes-ui.test.cjs:84-91)
- `Save and activate` sends `references`: `null` if all-references is checked, else the checked ids. It calls `updateMode("save", editingMode, name, instructions, references)` and reopens the editor on the new selection. (proven: src/application/workflows.js:204-212; tests/modes-ui.test.cjs:56-64, 81-83)
- Main save: `null` id creates a UUID custom mode; an existing custom mode is replaced and moved to the end; the saved mode becomes selected; ids are deduped; `null` refs mean all documents. (proven: src/meeting-modes.ts:175-190)
- Save errors: `Only custom modes can be edited.`, `Invalid mode reference files.`, `Mode name must contain between 1 and 60 characters.`, `Mode instructions must contain at most 8000 characters.` (proven: src/meeting-modes.ts:175-190)
- `Delete mode` asks `window.confirm("Delete this custom mode?")`, then `updateMode("delete", id)` and hides the editor. Main falls back to `general` if the deleted mode was selected and throws `Only custom modes can be deleted.` for others. (proven: src/application/workflows.js:213-217; src/meeting-modes.ts:192-198)
- `Cancel` hides the editor and invalidates pending loads. (proven: src/application/workflows.js:174)
- Other main errors: `Unknown meeting mode.` and `Unknown mode action.` (proven: src/meeting-modes.ts:171; src/main.ts:526)
- `Add reference files`: disables the button and Save, calls `addContext` (file dialog) and refreshes the Context library list. Status: failures as `<name>: <error or "Could not read this file.">` joined by spaces; else `<n> reference file added. Save and activate to apply your selection.` (`files` when n != 1); else `No new files added.` Prior checks are kept, new files are auto-checked, unsaved text is kept; with nothing readable: `No readable reference files yet.` (proven: src/application/workflows.js:175-203; tests/modes-ui.test.cjs:76-80)
- `app-mode-changed` (sent only when the overlay switches mode) re-renders the modes. (proven: src/application/workflows.js:378; src/main.ts:1077-1081)

## 8. Context library page (`#page-context`)

| Control | Text / attributes (verbatim) | Evidence |
|---|---|---|
| heading | h1 `Context library`; subtitle `Give your copilot the bigger picture.`; `#add-context` `＋ Add files` | (proven: src/application/index.html:121) |
| banner | strong `Your references, working together`; `Ready documents and saved text provide background for live AI requests. Edit a custom mode to select which documents it uses.` | (proven: src/application/index.html:122) |
| `form#context-text-form` | h2 `Direct context`; p `Paste background information, project details, or meeting preparation notes.` | (proven: src/application/index.html:124) |
| `#context-text` | label `Your notes`; textarea rows 7, maxlength 120000, placeholder `What should your copilot know?` | (proven: src/application/index.html:125) |
| `#context-text-hint` / `#save-context-text` | small role=status `Loading saved text…` / submit `Save text` (disabled) | (proven: src/application/index.html:126) |
| documents heading | h2 `Documents`; p `PDF, DOCX, PowerPoint (.pptx), text, Markdown, CSV, JSON, and source code · 20 MB per file · 120,000 characters across all context.`, line break, `Readable text is saved locally at import. Remove and re-add a document to update it. PowerPoint imports slide text in presentation order; images and speaker notes are excluded. Scanned PDFs require OCR.` | (proven: src/application/index.html:128) |
| `#context-empty` | `▤`; h2 `Add your reference documents`; p `Choose multiple files, including different formats, to use together.`; `#add-context-empty` `Choose files`; small `Removing a document leaves the original file intact.` | (proven: src/application/index.html:129) |
| `#context-list` | ul, `aria-label="Context files"` | (proven: src/application/index.html:130) |

- `#context-text` is disabled until the saved text loads. (proven: src/application/app.js:200, 231-233; tests/context-ui.test.cjs:30-31)
- `#context-text-hint` precedence: saving `Saving…`; else dirty `Unsaved changes. Save to use this text with your documents.`; else saved text non-blank `Saved text is included with your documents.`; else `Save text to include it with your documents.` (proven: src/application/app.js:195-199; tests/context-ui.test.cjs:36)
- A load failure gives the hint `Could not load saved text. Reopen the window to retry.` (proven: src/application/app.js:234)
- `Save text` is disabled unless loaded, not saving and dirty. (proven: src/application/app.js:197; tests/context-ui.test.cjs:32, 35, 39, 46)
- Submit → `saveContextText(value)`, then the notice `Context text saved.`, or `Context text cleared.` when trimmed empty. A failure keeps the text and re-enables Save. (proven: src/application/app.js:202-209; tests/context-ui.test.cjs:37-47)
- Main: non-string throws `Invalid context text.` Docs plus text over 120,000 characters throws `Context exceeds 120,000 characters. Remove documents or shorten the text before saving.` (proven: src/context-files.ts:25-31; src/context-extraction.ts:11)
- Add files: both add buttons are disabled and `#add-context` reads `Importing…`, then `＋ Add files` again. (proven: src/application/app.js:187-194)
- Main `app-context-add`: refused in stealth with `Turn off stealth mode before importing documents.`. It opens a dialog titled `Add meeting context`, multi-select, filter `Documents`. Cancel returns the current list; already-imported paths are skipped; an extraction error is stored on the file. (proven: src/main.ts:590; src/context-files.ts:38-61; tests/application-lifecycle.test.cjs:189)
- Extension filter: pdf docx pptx txt md csv json js jsx ts tsx py java c cpp h hpp cs go rs rb sh sql html css yaml yml xml swift kt. Files over 20 MB fail with `Documents must be 20 MB or smaller.` (proven: src/context-extraction.ts:6-12, 114)
- `renderFiles` sets the nav count, shows `#context-empty` iff there are no files, and lists rows in stored (import) order. (proven: src/application/app.js:163-168; src/context-files.ts:56-59)
- Row: icon = extension upper-cased; meta `<n> B` (under 1024) or `<ceil(n/1024)> KB` + ` · Added <toLocaleDateString>`, replaced by the `.file-error` text on error; badge `Ready` / `Not included`; `Remove` (`aria-label="Remove <name> from library"`, no confirm, raw error notice). (proven: src/application/app.js:169-179; tests/context-ui.test.cjs:33)
- `available` means no error and either a text snapshot or the original still exists. Remove drops only the library entry; the original file stays. (proven: src/context-files.ts:18-20, 79-82; tests/application.test.cjs:92-103)

## 9. Settings page (`#page-settings`)

- Heading: h1 `Settings`, subtitle `Choose how your copilot listens and thinks.` (proven: src/application/index.html:133)
- Stealth card: h2 `Stealth mode`; p `Hide the app from the Dock, Cmd+Tab, menu bar, and Mission Control. The floating overlay lets clicks pass through to your meeting, without taking focus. Use keyboard shortcuts to show, hide, move, scroll, and adjust it.`; warning `Screen-share protection is best effort. On macOS, full-screen sharing in Meet, Slack, or Teams may still show the overlay. Share a specific app window and verify the viewer’s screen before relying on it.` (proven: src/application/index.html:134)
- Stealth card controls: `#stealth-hint` (HTML `Press Option+Shift+S to restore the app. Restarting also restores normal mode.`), `#screen-share-protection` `Screen-share protection` with `aria-pressed`, and `#enter-stealth` `Enter stealth mode ` + `kbd#stealth-shortcut` `⌥ ⇧ S`. (proven: src/application/index.html:134)
- `#stealth-hint` when available: `Press <shortcut(STEALTH_HOTKEY)> to restore the app, even while it is working. Restarting restores normal mode.`; else `Stealth mode requires macOS and an available restore shortcut. Check Settings for shortcut conflicts.` (proven: src/application/app.js:148)
- `stealthAvailable` = macOS and the stealth shortcut registered. Enter stealth is disabled when not available. (proven: src/main.ts:181; src/application/app.js:144)
- Stealth errors: `Stealth mode currently supports macOS only.` and `Configure an available stealth shortcut in Settings before enabling stealth mode.` (proven: src/main.ts:268-269; tests/application-lifecycle.test.cjs:257-260)
- Screen-share protection: `aria-pressed` = `screenShareProtection`, and the button is disabled while in stealth. No CSS styles the pressed state. (inferred: src/application/app.js:145-147 — app.css has no `aria-pressed` selector)

| Card | Label (verbatim) | Control | Setting key | Options / constraints | Evidence |
|---|---|---|---|---|---|
| `AI agent` (`The service that generates your answers and meeting notes.`) | `Provider` | select | `AGENT_PROVIDER` | `OpenAI`=`openai`, `Cursor`=`cursor` | (proven: src/application/index.html:136-137) |
| AI agent | `Model` | select (required, `aria-describedby=model-hint`) | `AGENT_MODEL` | dynamic list below; `small#model-hint` | (proven: src/application/index.html:137) |
| AI agent | `Provider model ID` (`#custom-model-field`, hidden) | `input#custom-model` (no name), maxlength 200 | sent as `AGENT_MODEL` when `__custom__` | placeholder `Enter a model ID supported by the provider` | (proven: src/application/index.html:138; src/application/app.js:39-42) |
| AI agent | `API key` | password | `AGENT_API_KEY` | placeholder `Enter your agent API key`; `small#agent-key-hint` | (proven: src/application/index.html:139) |
| `Transcription` (`Choose on-device transcription or a cloud service that receives audio in short segments.`) | `Speech provider` | select | `STT_PROVIDER` | `macOS · Local, continuous listening`=`macos`, `OpenAI · Cloud`=`openai`, `Groq · Cloud`=`groq`, `Automatic · Based on available API key`=`auto` | (proven: src/application/index.html:141-142) |
| Transcription | `Audio source` | select | `AUDIO_SOURCE` | `System audio`=`system`, `Microphone`=`microphone`, `System audio and microphone`=`both` | (proven: src/application/index.html:144) |
| Transcription | `Meeting audio language` / `AI output language` | select `[data-language]` | `MEETING_AUDIO_LANGUAGE` / `OUTPUT_LANGUAGE` | en-US `English`, pt-BR `Portuguese (Brazil)`, es-ES `Spanish`, fr-FR `French`, de-DE `German`, it-IT `Italian`, ja-JP `Japanese`, ko-KR `Korean`, zh-CN `Mandarin Chinese` | (proven: src/application/index.html:145-146; src/settings-config.ts:1-4; src/application/app.js:88-91) |
| Transcription | `Check macOS permissions` / `Allow microphone` (hidden) | buttons; `p#permission-status` role=status (hidden) | - | see below | (proven: src/application/index.html:148-149) |
| Transcription | `Transcription API key` (`#stt-key-field`) | password | `STT_PROVIDER_API_KEY` | placeholder `Enter your transcription API key`; `small#stt-key-hint`; hidden iff provider `macos` | (proven: src/application/index.html:150; src/application/app.js:110, 210) |
| `Overlay appearance` (`Choose how opaque the floating reply panel is.`) | `Default opacity (%)` | number (min 30, max 100, step 1, required) | `OVERLAY_OPACITY` | small `30% is more transparent; 100% is fully opaque. Applies when saved, on startup, and when resetting the overlay. Keyboard shortcuts can still adjust it temporarily.` | (proven: src/application/index.html:164) |
| `Desktop` | `Overlay display` | select | `OVERLAY_DISPLAY` | `Primary display`=`primary`, `Display under cursor`=`cursor`, each display label (fallback `Display <id>`) = id, plus `Disconnected display` for a missing saved id | (proven: src/application/index.html:165; src/application/app.js:92-98; src/main.ts:624-626) |
| Desktop | `Open at login` | select | `AUTO_LAUNCH` | `Off`=`off`, `On`=`on` | (proven: src/application/index.html:165) |

| Shortcut label (verbatim) | Key | Default | Evidence |
|---|---|---|---|
| `Start or end session` | `HOTKEY` | `CommandOrControl+Shift+\` | (proven: src/application/index.html:154; src/settings-config.ts:16) |
| `Ask about your screen or audio` | `SCREEN_ASSIST_HOTKEY` | `CommandOrControl+Enter` | (proven: src/application/index.html:155; src/settings-config.ts:23) |
| `Start a new chat` | `CLEAR_CHAT_HOTKEY` | `CommandOrControl+R` | (proven: src/application/index.html:156; src/settings-config.ts:24) |
| `Open settings` | `SETTINGS_HOTKEY` | `CommandOrControl+,` | (proven: src/application/index.html:157; src/settings-config.ts:24) |
| `Region screenshot` | `SCREENSHOT_HOTKEY` | `Alt+Shift+Space` | (proven: src/application/index.html:158; src/settings-config.ts:17) |
| `Full screenshot` | `FULL_SCREENSHOT_HOTKEY` | `Alt+Ctrl+Space` | (proven: src/application/index.html:159; tests/application.test.cjs:18) |
| `Toggle stealth / restore app` (required) | `STEALTH_HOTKEY` | `Alt+Shift+S` | (proven: src/application/index.html:160; src/settings-config.ts:18) |
| `Show / hide overlay` | `OVERLAY_TOGGLE_HOTKEY` | `CommandOrControl+\` | (proven: src/application/index.html:163; src/settings-config.ts:18) |
| `Center / reset opacity` | `OVERLAY_RESET_HOTKEY` | `Alt+Shift+0` | (proven: src/application/index.html:163; src/settings-config.ts:23) |
| `Move left` / `Move right` / `Move up` / `Move down` | `OVERLAY_{LEFT,RIGHT,UP,DOWN}_HOTKEY` | `CommandOrControl+Left/Right/Up/Down` | (proven: src/application/index.html:163; src/settings-config.ts:19-20) |
| `Scroll reply up` / `Scroll reply down` | `OVERLAY_SCROLL_{UP,DOWN}_HOTKEY` | `CommandOrControl+Shift+Up/Down` | (proven: src/application/index.html:163; src/settings-config.ts:21) |
| `Decrease opacity` / `Increase opacity` | `OVERLAY_OPACITY_{DOWN,UP}_HOTKEY` | `Alt+Shift+-` / `Alt+Shift+=` | (proven: src/application/index.html:163; src/settings-config.ts:22) |

- Shortcut cards: `Keyboard shortcuts` with p `Use Alt for Option and Command for ⌘. To disable a shortcut, clear its field. Reset restores the default.` (proven: src/application/index.html:152)
- `Overlay shortcuts` card p: `Control the panel without switching away from your meeting. Hiding it keeps the latest reply and prevents streaming updates from showing it again. These shortcuts also work while an agent is busy.` (proven: src/application/index.html:163)
- Shortcut inputs are plain text holding Electron accelerator strings; nothing captures keys. (proven: src/application/index.html:154-163)
- Other defaults: provider `openai`, model `gpt-4.1-mini`, opacity `100`, both languages `en-US`, audio `system`, display `primary`, login `off`, STT `auto`. (proven: src/settings-config.ts:11-16)
- Reset buttons: once per shortcut key a `button.reset-shortcut` `Reset` is inserted after the input, with `aria-label="Reset <label> shortcut"`. Click restores the default in the field without saving. (proven: src/application/app.js:77-87)
- `populateSettings`: assigns all `settings.values` to the fields by name and blanks both key fields. (proven: src/application/app.js:100-105)
- `#agent-key-hint`: with a key, `A key is configured. Leave blank to keep it, or enter a replacement. Keys are saved encrypted on this Mac.`; without, `Keys are saved encrypted on this Mac.` (proven: src/application/app.js:106)
- `#stt-key-hint`: with a key, `A key is configured. Leave blank to keep it, or enter a replacement.`; without, `Use a key from your selected transcription provider.` (proven: src/application/app.js:107)
- Initial HTML for both key hints is `Stored encrypted on this Mac.` (proven: src/application/index.html:139, 150)
- Permission check: `#permission-status` shows `Screen recording: <s>. Microphone: <m>. Manage access in System Settings → Privacy & Security. Local transcription requests Speech Recognition on first use.` A falsy status would show `Permission checks are available on macOS.` (proven: src/application/workflows.js:362-368)
- `Allow microphone` is visible iff the mic is `not-determined`; it calls `requestMicrophone()` and then checks again. (proven: src/application/workflows.js:369-375; src/main.ts:514-519)

| OpenAI model id | Option text (verbatim) | Hint (verbatim) | Evidence |
|---|---|---|---|
| `gpt-6.2-sol` | `GPT-6.2 Sol · Recommended` | `A strong starting point for meeting help, follow-ups, and technical questions. Uses low reasoning effort for live assistance.` | (proven: src/application/app.js:7) |
| `gpt-6.1-terra` | `GPT-6.1 Terra · Screenshots & visual reasoning` | `Designed for understanding screenshots, diagrams, and visual context. Uses low reasoning effort for live assistance.` | (proven: src/application/app.js:8) |
| `gpt-6-luna` | `GPT-6 Luna · Lower cost` | `Efficient for focused questions, short summaries, and routine meeting help. Uses low reasoning effort.` | (proven: src/application/app.js:9) |
| `gpt-6.2-astra` | `GPT-6.2 Astra · Complex questions` | `The most capable option for demanding reasoning and system design. Uses medium reasoning effort; expect higher cost and potentially longer waits.` | (proven: src/application/app.js:10; tests/model-selection-ui.test.cjs:30-31) |
| `gpt-5.4-mini` | `GPT-5.4 mini · Efficient coding & vision` | `An efficient option for code and screenshot questions, with reasoning disabled for quick responses.` | (proven: src/application/app.js:11) |
| `gpt-4.1-mini` / `gpt-4.1` / `gpt-4o-mini` / `gpt-4o` | `GPT-4.1 mini (Default)` / `GPT-4.1` / `GPT-4o mini` / `GPT-4o` | none | (proven: src/application/app.js:12-15) |
| Cursor `composer-2.5` / `auto` | `Composer 2.5 (Default)` / `Automatic` | `Uses Composer through your Cursor API account.` / `Lets Cursor choose an available model for the request.` | (proven: src/application/app.js:17-20) |

- Every list ends with `Custom model…` (`__custom__`). (proven: src/application/app.js:32-33)
- Selection: the saved id if it is in the list; otherwise `__custom__` with the custom input pre-filled; with no saved id, the first choice. An unknown provider falls back to the OpenAI list. (proven: src/application/app.js:24-38; tests/model-selection-ui.test.cjs:26-29, 38-40)
- Changing provider remembers the current pick for the old provider and restores the new provider's earlier pick. (proven: src/application/app.js:211-215; tests/model-selection-ui.test.cjs:33-37)
- The custom field is visible and required iff `__custom__` is selected. (proven: src/application/app.js:43-46; tests/model-selection-ui.test.cjs:32, 39)
- `#model-hint` = the choice's hint, or for custom `Enter a model ID supported by your provider.`, or otherwise `An existing model option; newer recommended choices are also available.` Then the suffix ` Availability depends on your API account. Your current selection is preserved until you save.` (proven: src/application/app.js:47-48)
- The HTML initial hint is `Model choices update for your selected provider. Availability depends on your account.` (proven: src/application/index.html:137)
- Cursor with no saved model reports `composer-2.5`. (proven: src/settings.ts:35)
- Save bar: `#save-hint` (`Changes apply immediately after saving.`) and `#save-settings` `Save settings`. (proven: src/application/index.html:166)
- `#save-settings` is disabled when busy, listening, a session exists, or a save is running. (proven: src/application/app.js:160)
- `#save-hint`: listening gives `Stop listening before saving settings.`; busy gives `Wait for the current action to finish.`; else `Changes apply immediately after saving.` (proven: src/application/app.js:161)
- Submit sends every named field from `FormData(form)`, with `AGENT_MODEL` set to `selectedModel()`. On success it re-runs `populateSettings(result)` and shows `Settings saved. Your copilot is ready to use them.`; on failure, a raw error notice. Either way it re-renders. (proven: src/application/app.js:217-222)
- Native `required`/`min`/`max`/`step` checks block submit before the handler runs (empty stealth key, opacity out of range, empty custom model). (inferred: src/application/index.html:137-138, 160, 164 — standard HTML constraint validation runs before `submit`)
- Main refusals: `Turn off stealth mode before changing settings.`; `Stop listening and wait for the current action before changing settings.` (proven: src/main.ts:454-455; tests/application-lifecycle.test.cjs:141, 188)
- Validation errors: `Invalid settings.`; `Enter a value for <KEY>.`; `<KEY> is too long.` (over 200); `Choose a supported agent provider.`; `Choose a supported transcription provider.`; `Choose a supported language.`; `Choose an audio source.`; `Choose a display.`; `Choose a login preference.`; `Overlay opacity must be a whole percentage between 30 and 100.`; `Each action needs a different shortcut.` (compared after normalizing); `Invalid API key.` (proven: src/settings-config.ts:53-79; tests/application.test.cjs:9-25)
- Shortcut registration: every global shortcut is re-registered. Failure throws `Cannot register <accel>. Choose a different shortcut.` and restores the previous shortcuts, stealth included. (proven: src/main.ts:459-474; tests/application-lifecycle.test.cjs:143-145, 254-255)
- Main then saves, applies opacity, sets the login item (macOS only), resets the overlay if the display changed, resets agent and transcription, clears the startup error, and returns `publicSettings()`. (proven: src/main.ts:475-485; tests/application-lifecycle.test.cjs:146-150)
- A blank API key keeps the stored one; keys are never returned to the UI. Encryption failure throws `macOS credential encryption is unavailable. Settings were not saved.` (proven: src/settings-config.ts:75-78; src/settings.ts:39-50; tests/application.test.cjs:60-76)

## 10. IPC bridge (`window.meetingCopilot`)

| Method | Channel | Main returns | Throws / notes | Evidence |
|---|---|---|---|---|
| `getState()` | `app-state` | `appState()` | works while locked | (proven: src/application-preload.ts:4; src/main.ts:436) |
| `onState(cb)` | event `app-state` | returns an unsubscribe fn | pushed by `publishAppState` | (proven: src/application-preload.ts:5-9; src/main.ts:189-190) |
| `action(a)` | `app-action` | `undefined` | section 4 table | (proven: src/application-preload.ts:10; src/main.ts:437-451) |
| `ask(q, screen, smart)` | `app-chat` | `boolean` (completed) | section 4 | (proven: src/application-preload.ts:11; src/main.ts:487-490) |
| `setScreenContext(b)` | `app-screen-context` | `undefined` | `Invalid screen setting.` | (proven: src/application-preload.ts:12; src/main.ts:491) |
| `onAskShortcut` / `onNewChat` / `onOpenPage(page)` | events `app-ask-shortcut` / `app-new-chat` / `app-open-page` | no unsubscribe | pages: `settings`, `history`, `modes` | (proven: src/application-preload.ts:13-15; src/main.ts:75, 225-237) |
| `cancelChat()` / `clearChat()` | `app-chat-cancel` / `app-chat-clear` | `undefined` | clear refuses when busy | (proven: src/application-preload.ts:16-17; src/main.ts:492-496) |
| `permissions()` | `app-permissions` | snapshot `{supported, required[], screen, microphone, speech, granted, ready, checking, error}` | works while locked | (proven: src/application-preload.ts:18; src/main.ts:497-501; src/permissions.ts:43-49) |
| `requestPermission(kind)` / `completePermissions()` | `app-permission-request` / `app-permission-complete` | snapshot | section 3 | (proven: src/application-preload.ts:19-20; src/main.ts:502-513) |
| `requestMicrophone()` | `app-request-microphone` | `boolean` granted (the UI ignores it) | - | (proven: src/application-preload.ts:21; src/main.ts:514-519) |
| `onModeChanged(cb)` / `listModes()` | event `app-mode-changed` / `app-mode-list` | `{selected, modes[{id,title,instructions,referenceIds?,description?,group?,icon?,builtIn}]}` | - | (proven: src/application-preload.ts:22-23; src/main.ts:520; src/meeting-modes.ts:155-162) |
| `updateMode(action, id, title?, instructions?, refs?)` | `app-mode-update` | modes list | `choose`/`save`/`delete`; also pushes `overlay-session` | (proven: src/application-preload.ts:24; src/main.ts:521-529) |
| `listMeetings(q)` / `getMeeting(id)` | `app-history-list` / `app-history-get` | `[{id,title,startedAt,endedAt,hasNotes}]` / `{id,title,startedAt,endedAt,transcript,notes}` | section 6 | (proven: src/application-preload.ts:25-26; src/main.ts:530-534; src/meeting-history.ts:5-14) |
| `editMeeting` / `deleteMeeting` / `generateNotes` | `app-history-edit` / `-delete` / `-notes` | Meeting / `undefined` / Meeting | busy refusal | (proven: src/application-preload.ts:27-30; src/main.ts:535-544, 561-571) |
| `exportMeeting(id, copy=false)` | `app-history-export` | `boolean` | - | (proven: src/application-preload.ts:29; src/main.ts:545-560) |
| `askHistory(id, q, query)` | `app-history-ask` | `string` answer | section 6 | (proven: src/application-preload.ts:31; src/main.ts:572-586) |
| `onHistoryChanged(cb)` | event `app-history-changed` | returns an unsubscribe fn | sent only by archiving | (proven: src/application-preload.ts:32-36; src/main.ts:98, 106) |
| `saveSettings(obj)` | `app-save-settings` | `{values, shortcutDefaults, hasAgentKey, hasTranscriptionKey}` | section 9 | (proven: src/application-preload.ts:37; src/settings.ts:30-42) |
| `listContext()` / `addContext()` / `removeContext(id)` | `app-context-list` / `-add` / `-remove` | `[{id,name,size,addedAt,error?,available}]` | remove: `Invalid file.` | (proven: src/application-preload.ts:38-42; src/main.ts:587-591; src/context-files.ts:18-20) |
| `getContextText()` / `saveContextText(t)` | `app-context-text-get` / `-save` | `string` | section 8 | (proven: src/application-preload.ts:39-40; src/main.ts:588-589) |

- `app-open-page` comes from SETTINGS_HOTKEY, the tray's `Settings`/`History`, and overlay buttons. If the window was just created it waits for `did-finish-load`. Ignored in stealth. (proven: src/main.ts:215, 225-237, 338, 694-695, 1076)
- `onOpenPage` handling: `showPage(page)`, plus a list load for history and the selected-mode editor for modes. (proven: src/application/workflows.js:73-77)

## 11. Keyboard handling

- The renderer registers no key listeners. (inferred: src/application/app.js:1-247 — grep for keydown/keyup/Escape in src/application/*.js found nothing)
- Enter works only through implicit form submission: in `#meeting-search` it opens the first result, in `#history-question` it runs `Ask matches`, in `#meeting-title` it saves the meeting, in `#mode-name` it saves the mode; in the textareas it inserts a newline. (inferred: src/application/index.html:73-76 — HTML implicit-submission rules, also lines 87-89, 92-96, 108-116)
- Window-local accelerators: `before-input-event` keyDown, not auto-repeat, needs meta, ctrl or alt. Code `Backslash` maps to `\` and `Arrow` is stripped. If it equals a configured shortcut after normalizing, it calls `preventDefault` and runs the handler. (proven: src/main.ts:348-363; tests/application-lifecycle.test.cjs:156-160)
- All non-empty shortcuts are also registered globally. Every handler is blocked until setup is done, except STEALTH while in stealth. (proven: src/main.ts:341-346, 1001-1008; tests/application-lifecycle.test.cjs:390-395)
- SCREEN_ASSIST_HOTKEY: does nothing when busy; a visible focused overlay takes it first; otherwise, with the workspace visible and focused (and not in stealth), it sends `app-ask-shortcut`, which runs `showPage("meeting")` and `#ask-ai.requestSubmit()`. (proven: src/main.ts:239-245; src/application/workflows.js:69-72; tests/application-lifecycle.test.cjs:154-155)
- CLEAR_CHAT_HOTKEY clears the chat if not busy (sends `app-new-chat`). SETTINGS_HOTKEY opens Settings. HOTKEY ends a paused session or toggles capture. (proven: src/main.ts:322, 337-338, 800-803; tests/application-lifecycle.test.cjs:152-153, 298-300)
- `normalizeShortcut`: lower-case and split on `+`; `commandorcontrol`/`cmdorctrl` become `cmd` on macOS and `ctrl` elsewhere; `command`→`cmd`, `option`→`alt`, `control`→`ctrl`; keys `return`→`enter`, `esc`→`escape`, `backslash`→`\`, `comma`→`,`; modifiers sorted. (proven: src/settings-config.ts:39-51)

## 12. macOS-specific behaviour a Windows port must replace

- Glyph formatting: `shortcut()` always prints `⌘ ⌥ ⌃ ⇧`. On Windows `CommandOrControl` means Ctrl, so it needs a Ctrl/Alt/Shift formatter; the static `⌘ \`, `⌥ ⇧ Space`, `⌥ ⌃ Space` and `⌥ ⇧ S` in the HTML are also affected. (proven: src/application/app.js:75; src/settings-config.ts:43; src/application/index.html:45, 65, 134)
- Copy that names macOS: `on this Mac`, `menu bar`, `Dock, Cmd+Tab, menu bar, and Mission Control`, `Check macOS permissions`, `System Settings → Privacy & Security`, `macOS · Local, continuous listening`, `Use Alt for Option and Command for ⌘.`, `Press Option+Shift+S`, `Restricted by macOS`, `Approve each permission in macOS.`, and the onboarding footnote. (proven: src/application/index.html:15-23, 37, 84, 134-152; src/application/permissions.js:4, 21; src/application/app.js:106, 148; src/application/workflows.js:367)
- Permission gate: macOS only. Off macOS onboarding is skipped and the Settings check reports `granted`/`granted`. The System Settings deep links (`x-apple.systempreferences:`) and the speech helper (`/usr/bin/open`) have no Windows equivalent in the source. (proven: src/main.ts:1026-1041; src/permissions.ts:27; src/application/workflows.js:366-367)
- Stealth (activation policy, Dock, Mission Control) is macOS only: `stealthAvailable` is false and Enter stealth stays disabled elsewhere. (proven: src/main.ts:181, 268, 273-289)
- `Open at login` is applied only on macOS (`app.setLoginItemSettings`). (proven: src/main.ts:478)
- The mic-denied pre-check before capture is macOS only. (proven: src/main.ts:812-815)
- The `macos` STT provider (on-device speech helper) is the `auto` default when no STT key exists. (proven: src/transcription/config.ts:10-18)
- Window chrome: `titleBarStyle: "hiddenInset"` with 66px sidebar top padding, and `-webkit-app-region: drag` on the sidebar and title bar. (proven: src/main.ts:208; src/application/app.css:3-4)
- Secret storage error text names macOS. (proven: src/settings.ts:50)

## 13. Quirks / likely bugs

- Three blocking `window.confirm` dialogs (Electron, not macOS-specific) need native GPUI equivalents: `Delete this custom mode?`, `Replace these notes with a new AI summary?`, `Delete this transcript and its notes from Meeting Copilot?`. (proven: src/application/workflows.js:214, 312, 330)

- `clip` is never produced, so `live` is always true unless the config throws. That makes `Recording your meeting`, `Recording a meeting clip`, `Stop recording ` and `Cloud transcripts appear when you pause or stop recording.` effectively unreachable. (proven: src/transcription/config.ts:24-38; src/transcription/service.ts:19-21; src/main.ts:173-178)
- Built-in modes carry `referenceIds: []` (intended: a test asserts `templates do not inherit unrelated library files`), so `getAgentContext` skips every library document and only the direct text is used. That contradicts the banner `Ready documents and saved text provide background for live AI requests.` The exception is legacy `technical`, which has no `referenceIds` and so uses all documents. (proven: src/meeting-modes.ts:125-130; src/context-files.ts:67-71; src/main.ts:907-910; tests/meeting-history.test.cjs:92)
- `Use all documents` is checked in the HTML but forced off for built-in copies and new modes, so a new mode saves `[]` (no documents) unless the user ticks it. (proven: src/application/index.html:113; src/application/workflows.js:116, 207-208)
- Saving an existing custom mode moves it to the end of the list and activates it. (proven: src/meeting-modes.ts:188-189)
- Error notices from app.js (settings save, context add/remove/text, list load) keep the Electron `Error invoking remote method` prefix, while workflows.js strips it. (proven: src/application/app.js:178, 190, 207, 220, 229; src/application/workflows.js:15)
- During a paused session Save settings is disabled, yet the hint still says `Changes apply immediately after saving.` (proven: src/application/app.js:160-161)
- The `Open floating widget` kbd `⌘ \` is hard-coded and ignores OVERLAY_TOGGLE_HOTKEY. (proven: src/application/index.html:45; src/application/app.js:134-137)
- `#history-new-chat-shortcut` is never hidden, so an empty CLEAR_CHAT_HOTKEY leaves an empty styled pill. (proven: src/application/workflows.js:33; src/application/app.css:17)
- The History `Ask “…”` bar ignores the search filter (it always uses the 8 most recent meetings), while `Ask matches` uses it. (proven: src/application/workflows.js:299, 338, 350; tests/history-ui.test.cjs:50)
- Because `#history-question` is `required`, the prompt's fallback to the search text is reachable only from `Ask about this meeting`. (inferred: src/application/index.html:89 — native validation blocks an empty `Ask matches` submit)
- Locale-formatted dates (history rows, context `Added`, default meeting title) depend on the OS locale; the exact Windows output has not been checked. (unknown: compare `toLocaleString`/`toLocaleDateString` output under Electron on Windows for src/application/workflows.js:236, src/application/app.js:173, src/meeting-history.ts:47)
- A whitespace-only search hides the Ask bar (trimmed) but can show `No sessions match that search.` (untrimmed). (proven: src/application/workflows.js:221, 246, 285)
- A failed history load leaves the previous rows on screen. (proven: src/application/workflows.js:250-257)
- `Save changes` gives no success notice. `Generate notes` discards an unsaved title edit. Export and Copy use the stored copy and are not disabled while busy. (proven: src/application/workflows.js:37, 304-323; src/main.ts:547, 569)
- The session clock keeps running while paused and shows minutes past 59 (for example `75:03`). (proven: src/application/workflows.js:17-23)
- If the context data load fails once it is never retried (`workspaceDataLoaded = true`); the text box stays disabled. (proven: src/application/app.js:229-235)
- The settings form is not refreshed by state pushes: display, language and key-presence changes appear only after a save or reload. (proven: src/application/app.js:219, 238-243)
- There is no UI path to delete a stored API key; blank means keep. (proven: src/settings-config.ts:77; src/settings.ts:47)
- `#improve-solution.disabled` is written twice per render; the later busy/conversation rule wins. (proven: src/application/app.js:143-146, 158)
- The Transcript page copies the untrimmed text but displays the trimmed text. (proven: src/application/app.js:113, 186; tests/transcript-ui.test.cjs:88-93)
- `Continue →` reloads the whole page (`window.location.reload()`), so the port must re-initialize all workspace state after unlock. (proven: src/application/permissions.js:39)
- The `Permission checks are available on macOS.` branch is dead because main always returns a snapshot. (proven: src/application/workflows.js:366-368; src/main.ts:497-501)
- Context `Remove` has no confirm; meeting `Delete` is a permanent file removal with no undo. (proven: src/application/app.js:177-178; src/meeting-history.ts:72-74)
