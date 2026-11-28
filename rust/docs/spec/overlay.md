# Overlay window spec (floating widget)
Sources: `src/overlay/{index.html,overlay.js,markdown.js,overlay.css}`, `src/preload.ts`, `src/types.ts`, `src/overlay-layout.ts`, overlay-window parts of `src/main.ts`; tests `tests/overlay-markdown.test.cjs`, `tests/overlay-layout.test.cjs`.
Recorded 2026-11-28 from branch rust-app.

- Scope: paths are relative to `D:\meeting-copilot`. Session flows (when each state is sent) belong to the main.ts spec; this file lists only what the overlay receives and renders. (inferred: src/main.ts:122 — scope note; sendState is the main producer, with direct sends at main.ts:400 and 681)

## 1. Native window (main.ts)

| Property | Value | Evidence |
|---|---|---|
| Initial size | width `OVERLAY_WIDTH = 840`, height `OVERLAY_MIN_HEIGHT = 140` | (proven: src/main.ts:606-607) |
| Initial position | centered horizontally in `selectedDisplay().workArea`, `y = area.y + 32`, then `constrainOverlay` | (proven: src/main.ts:650-651) |
| Display choice | `OVERLAY_DISPLAY`: `cursor` = display nearest cursor; numeric id = that display; anything else/unknown id = primary (default `primary`) | (proven: src/main.ts:628-632) |
| BrowserWindow options | `frame:false, transparent:true, alwaysOnTop:true, skipTaskbar:true, resizable:false, hasShadow:false, focusable:true, show:false` | (proven: src/main.ts:652-661) |
| webPreferences | preload `preload.js`, `contextIsolation:true, nodeIntegration:false, sandbox:true` | (proven: src/main.ts:662-667) |
| Content protection | `setContentProtection(stealth \|\| screenShareProtection)` at create and on every toggle | (proven: src/main.ts:260-261,274-275,299-300,669) |
| Stealth flags at create | `setFocusable(!stealth)`, `setIgnoreMouseEvents(stealth)`, `setHiddenInMissionControl(stealth)` | (proven: src/main.ts:670-672) |
| Native opacity | always `setOpacity(1)`; transparency is done in CSS | (proven: src/main.ts:673) |
| Workspaces | `setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true, skipTransformProcessType: stealth })`, set only at create | (proven: src/main.ts:674) |
| Z-level | `setAlwaysOnTop(true, "screen-saver")` | (proven: src/main.ts:675) |
| Navigation lockdown | `setWindowOpenHandler` denies all, `will-navigate` prevented | (proven: src/main.ts:677-678) |
| Initial payload | on `did-finish-load` sends `overlay-state` (currentState) then `overlay-session` | (proven: src/main.ts:680-683) |
| Created | once at startup after opacity is loaded; recreated lazily if closed (`overlay=null` on `closed`) | (proven: src/main.ts:376,684-686,1045-1052) |
| Show method | always `showInactive()` (never steals focus), and only when not `overlaySuppressed` and permissions ready | (proven: src/main.ts:133-135) |
| CSP | `default-src 'self'; style-src 'self'; script-src 'self'` | (proven: src/overlay/index.html:5-8) |
| Document title | `Meeting Copilot` | (proven: src/overlay/index.html:9) |

- Window-local shortcuts: a `before-input-event` hook turns keyDown with meta/ctrl/alt into an accelerator, normalizes it and runs the matching global hotkey handler, so hotkeys also work while the overlay is focused. (proven: src/main.ts:348-363)
- The overlay is hidden around screen captures: chat-with-screen waits 100 ms after hiding; screenshot flows wait 80 ms. Afterwards it is re-shown with `showInactive` only if it was visible and not suppressed. (proven: src/main.ts:861-877)
- Screenshot flow hides the overlay before capture, and if capture returns null it re-shows it without sending a state. (proven: src/main.ts:940-953)

### Geometry helper `constrainOverlay(bounds, workArea)`
- `width = min(b.w, wa.w)`, `height = min(b.h, wa.h)`, `x = min(max(b.x, wa.x), wa.x + wa.w - width)`, `y` likewise: clamps fully inside the work area and handles negative origins. (proven: src/overlay-layout.ts:4-12)
- Test: `{2000,1000,840x300}` in `{0,25,1440x875}` -> `{600,600,840x300}`. (proven: tests/overlay-layout.test.cjs:6)
- Test: `{-2000,-1200,840x140}` in `{-1920,-1080,1920x1080}` -> `{-1920,-1080,840x140}`. (proven: tests/overlay-layout.test.cjs:7)
- Test: `{100,52,840x400}` in `{0,0,640x300}` -> `{0,0,640x300}` (size shrinks to work area). (proven: tests/overlay-layout.test.cjs:8)

### Resize, move, reset
- Renderer sends `overlay-height` (number); main accepts it only from the overlay webContents and only if it is a finite number. (proven: src/main.ts:1092-1096)
- `height = min(round(workArea.height * 0.55), max(140, ceil(contentHeight)))`, using the work area of the display matching the current bounds; width/x/y kept, then `constrainOverlay`. Growth keeps the top edge and only moves up when clamped. (proven: src/main.ts:609-622)
- Move hotkeys step the window by 40 px (`OVERLAY_LEFT/RIGHT/UP/DOWN_HOTKEY`) and clamp to `getDisplayMatching(next)`, so it can walk onto a neighbouring display. (proven: src/main.ts:327-330,385-390)
- Reset (`OVERLAY_RESET_HOTKEY`): re-centers horizontally on the selected display at `y = area.y + 32` (keeps the current size) and resets opacity to the settings default. (proven: src/main.ts:408-414)
- Default move/scroll/opacity/reset accelerators: `CommandOrControl+Left/Right/Up/Down`, `CommandOrControl+Shift+Up/Down`, `Alt+Shift+-`, `Alt+Shift+=`, `Alt+Shift+0`. (proven: src/settings-config.ts:19-23)

### Opacity mapping
- Main keeps `overlayOpacity` in [0.3, 1]; the hotkeys step it by ±0.1, rounded to 2 decimals. (proven: src/main.ts:392-395)
- The default comes from the `OVERLAY_OPACITY` percent (integer 30-100) / 100, falling back to 1 for invalid input (settings default `"100"`). (proven: src/main.ts:403-406)
- On change, main re-sends `currentState` with the new `opacity` and `shortcuts` on `overlay-state`. Status/text are unchanged, so the markdown is not re-rendered but `fitWindow` still runs. (proven: src/main.ts:397-401)
- Renderer: `bg = clamp(state.opacity ?? 1, 0.3, 1)` goes to `--background-opacity`; `--text-opacity = min(1, bg*2)`. Text stays fully opaque down to 0.5; at 0.3 it is 0.6. (proven: src/overlay/overlay.js:54-56)
- `--background-opacity` drives the opacity of `.card::before` (background, border and shadow together); `--text-opacity` drives `.row`, `.text`, the composer, the toolbar and the brand image. (proven: src/overlay/overlay.css:44,80,146,277,299,335)
- Both CSS vars are set before the `hidden` early return. (proven: src/overlay/overlay.js:54-63)

### Dismiss / visibility
- `overlay-dismiss` (from Escape or "Hide widget") is accepted only from the overlay sender; it sets `overlaySuppressed = true` and hides the window. (proven: src/main.ts:369-372,1069)
- While suppressed, `sendState` still pushes state but never re-shows the window; only `toggleOverlayVisibility` clears the flag. (proven: src/main.ts:127-135,369-383)
- Toggle when the current status is `hidden`: shows `answer` with `latestReply` if there is one, else `idle` with text "" and label `Stealth`/`Ready`. Otherwise it re-sends the current state. (proven: src/main.ts:379-382)
- `sendState` publishes `overlay-session` when the window goes from not visible to visible. `publishAppState` only pushes the session while the overlay is visible. (proven: src/main.ts:134-136,189-192)

## 2. IPC bridge (`window.copilot`, preload.ts)

| Method | Channel / direction | Evidence |
|---|---|---|
| `onState(cb)` | `overlay-state` main->renderer, payload `OverlayState` | (proven: src/preload.ts:5-9) |
| `onSession(cb)` | `overlay-session` main->renderer | (proven: src/preload.ts:10-12) |
| `action(action, question?, screen?)` | `ipcRenderer.invoke("overlay-action", …)` returns a Promise | (proven: src/preload.ts:13-15) |
| `onAskShortcut(cb)` | `overlay-ask-shortcut` | (proven: src/preload.ts:16-18) |
| `onFocusComposer(cb)` | `overlay-focus-composer` | (proven: src/preload.ts:19-21) |
| `onNewChat(cb)` | `overlay-new-chat` | (proven: src/preload.ts:22-24) |
| `dismiss()` | `send("overlay-dismiss")` | (proven: src/preload.ts:25-27) |
| `onScroll(cb)` | `overlay-scroll`, payload px distance | (proven: src/preload.ts:28-30) |
| `resize(h)` | `send("overlay-height", h)` | (proven: src/preload.ts:31-33) |

- `OverlayState = { status, text, label?, stealth?, opacity?, shortcuts?: {record, answer, screenshot, fullScreenshot, toggle, stealth} }`. (proven: src/types.ts:10-17)
- Main always fills every field: `{status, text, label, stealth, opacity: overlayOpacity, shortcuts: overlayShortcuts()}`. (proven: src/main.ts:122-127)
- Shortcut map: record=`HOTKEY`, answer=`SCREEN_ASSIST_HOTKEY`, screenshot=`SCREENSHOT_HOTKEY`, fullScreenshot=`FULL_SCREENSHOT_HOTKEY`, toggle=`OVERLAY_TOGGLE_HOTKEY`, stealth=`STEALTH_HOTKEY`. Each value is the env value trimmed, or the default. (proven: src/main.ts:118-120,365-367)
- Session payload: `{startedAt, listening, busy, mode, modes:[{id,title}], chatActive, useScreenContext, screenShareProtection: stealth||screenShareProtection, transcript}`. (proven: src/main.ts:194-200)
- `overlay-action` handler: rejects other senders (`Unauthorized window.`), throws `Complete macOS permission setup before using the overlay.` if permissions are not ready, and returns `undefined` (no-op) while in stealth or a stealth transition. (proven: src/main.ts:1070-1073)
- Action names: `dashboard`, `screen-share-protection`, `settings`, `history`, `modes`, `mode`(question=id), `screen-context`(screen=bool), `new-chat`, `stop-chat`, `improve-solution`, `chat`(question,screen), `audio`, `end`; anything else throws `Unknown overlay action.` Only `chat`/`improve-solution` return a boolean. (proven: src/main.ts:1074-1090)
- Scroll hotkeys send `overlay-scroll` with -160 / +160. (proven: src/main.ts:331-332)

## 3. DOM structure (top to bottom inside `#card`)

| Element | Content / attributes | Evidence |
|---|---|---|
| `div#card.card.hidden[data-status=hidden]` | root; flex column | (proven: src/overlay/index.html:13) |
| `header.row` > `span.drag-handle` | glyph `⠿`, title `Drag overlay`, aria-hidden | (proven: src/overlay/index.html:15) |
| `span#pill.pill` | initial text `Ready` | (proven: src/overlay/index.html:15) |
| `div.shortcuts` | aria-label `Keyboard shortcuts`; six `span.shortcut-item` chips, each a label span plus a `kbd#shortcut-<action>` | (proven: src/overlay/index.html:16-23) |
| chip record | title `Start / stop recording`, label `Record`, `kbd#shortcut-record` | (proven: src/overlay/index.html:17) |
| chip answer | title `Ask about your screen or audio`, label `Ask AI` | (proven: src/overlay/index.html:18) |
| chip screenshot | title `Screenshot`, label `Screenshot` | (proven: src/overlay/index.html:19) |
| chip fullScreenshot | title `Full screenshot`, label `Full screenshot` | (proven: src/overlay/index.html:20) |
| chip toggle | title `Show / hide overlay`, label `Show/hide` | (proven: src/overlay/index.html:21) |
| chip stealth `#stealth-control` | title `Enter stealth mode`, label `span#stealth-shortcut-label` = `Stealth` | (proven: src/overlay/index.html:22) |
| `div#text.text.markdown` | rendered reply | (proven: src/overlay/index.html:25) |
| `button#overlay-improve-solution` | `Improve solution`, hidden by default | (proven: src/overlay/index.html:26) |
| `form#overlay-ask.overlay-composer` > `input#overlay-question` | aria-label `Your question`, `maxlength=4000`, placeholder `Ask anything about your screen…` | (proven: src/overlay/index.html:27-28) |
| `button#overlay-stop-chat` | `Stop`, hidden | (proven: src/overlay/index.html:29) |
| `button#overlay-send[type=submit]` | `↵`, aria-label/title `Ask AI` | (proven: src/overlay/index.html:30) |
| `div#overlay-toolbar` > `button#overlay-settings.widget-brand` | `<img src="../assets/app.png" 28x28 alt="">`, aria-label `Open Settings`, title `Settings` | (proven: src/overlay/index.html:33) |
| app.png source | build copies `build/icon.png` to `dist/assets/app.png` | (proven: package.json:9) |
| `.widget-controls` > `label.screen-switch` | title `Include your screen with questions`; checkbox `#overlay-include-screen` + text `▧ Screen` | (proven: src/overlay/index.html:35) |
| `button#overlay-screen-share-protection` | `◉ Protect`, `aria-pressed=false`, title `Best-effort protection for screen sharing` | (proven: src/overlay/index.html:36) |
| `select#overlay-mode` | aria-label `Mode` (+ sr-only `Mode`), options filled from session | (proven: src/overlay/index.html:37) |
| `button#overlay-audio` | `Listen` | (proven: src/overlay/index.html:38) |
| `output#overlay-clock` | hidden until a session starts | (proven: src/overlay/index.html:40) |
| `button#overlay-history` | `History` | (proven: src/overlay/index.html:41) |
| `details#overlay-more.widget-more` | summary `•••` (aria-label `More widget controls`); buttons `Open workspace`(#overlay-dashboard), `Modes & files`(#overlay-modes), `New chat`(#overlay-new-chat), `End session`(#overlay-end, hidden), `Transcript`(#overlay-transcript-toggle, aria-pressed=false), `Hide widget`(#overlay-hide) | (proven: src/overlay/index.html:42-49) |
| `div#overlay-transcript.text.transcript` | hidden; plain-text transcript | (proven: src/overlay/index.html:51) |
| Scripts | `markdown.js` then `overlay.js` (global `renderMarkdown`) | (proven: src/overlay/index.html:53-54) |

- There are no copy buttons and no clipboard code in the overlay. (inferred: src/overlay/index.html:13-52 — grep for clipboard/copy in src/overlay and preload finds nothing)
- Screenshot answers are copied to the clipboard by main after completion. (proven: src/main.ts:960)

## 4. render(state)

- Status `hidden`: adds class `hidden` (display:none), sets `data-status=hidden`, clears `#text` and its `data-source`, and returns. Pill, shortcuts, stealth and toolbar are not touched and no resize is requested. (proven: src/overlay/overlay.js:57-63)
- Otherwise: removes `hidden`, sets `data-status = status`, sets the pill to `state.label || labels[status] || status`. (proven: src/overlay/overlay.js:64-66)
- Default labels: hidden/idle `Ready`, recording `Recording`, transcribing `Transcribing`, thinking `Thinking`, answer `Reply`, error `Error`. (proven: src/overlay/overlay.js:15-23)
- Stealth chip: title `Exit stealth mode / restore application` when stealth, else `Enter stealth mode`; label `Restore` when stealth, else `Stealth`; hidden when `shortcuts.stealth` is falsy. (proven: src/overlay/overlay.js:68-71)
- Each `shortcuts[action]`: chip hidden if the accelerator is empty; `kbd` text = `macShortcut(acc)`; chip `aria-label = "<title>: <raw accelerator>"`. If `shortcuts` is missing, the previous chip values stay. (proven: src/overlay/overlay.js:72-75)
- Stealth hides `#overlay-toolbar`, `#overlay-ask` and `#overlay-transcript`, and adds class `click-through`. The header and `#text` stay visible. (proven: src/overlay/overlay.js:76-81)
- `Improve solution` is visible only when not stealth, status is `answer`, and the text contains a triple backtick anywhere. (proven: src/overlay/overlay.js:80; tests/overlay-markdown.test.cjs:87-96)
- Every non-hidden render ends with `fitWindow()`, including every streamed token. (proven: src/overlay/overlay.js:82)
- Test: an `answer` state renders `<h2>`/`<strong>` and escapes `<b>`; `data-status` becomes `answer`. (proven: tests/overlay-markdown.test.cjs:81-86)

### macShortcut(accelerator) -> glyphs (all platforms)
- The accelerator is split on `+`, each token is lowercased and looked up, and unknown tokens are `toUpperCase()`d; no separator is used. (proven: src/overlay/overlay.js:10-13)
- Map: alt/option `⌥`, shift `⇧`, control/ctrl `⌃`, command/cmd/commandorcontrol/cmdorctrl `⌘`, space `␣`, return/enter `↩`, escape/esc `⎋`, left `←`, right `→`, up `↑`, down `↓`, tab `⇥`, backspace `⌫`, delete `⌦`, plus `+`. (proven: src/overlay/overlay.js:11)
- Defaults render as: record `⌘⇧\`, answer `⌘↩`, screenshot `⌥⇧␣`, fullScreenshot `⌥⌃␣`, toggle `⌘\`, stealth `⌥⇧S`. (proven: src/settings-config.ts:16-23; src/overlay/overlay.js:11-12)
- Tokens are not trimmed, and `Super` becomes `SUPER`, `PageUp` becomes `PAGEUP`. (inferred: src/overlay/overlay.js:12 — toUpperCase fallback, verified with a node probe)

### Status catalogue (what main sends; all text goes through renderMarkdown)

| Status | Pill (label) | Text strings sent | Card/pill visuals | Evidence |
|---|---|---|---|---|
| idle | `Ready` or `Stealth` | `""` (toggle with no reply / new chat) | default border, pill `#e6e8f2` on transparent | (proven: src/main.ts:381) |
| idle | `Ready` | `Recording stopped. Your copilot is ready when you are.` | same | (proven: src/main.ts:767) |
| idle | `Ask AI` | `Response stopped.` | same | (proven: src/main.ts:920) |
| idle | `Stealth` | `Stealth mode is on. ${displayHotkey(STEALTH_HOTKEY)} restores the app.\n${displayHotkey(HOTKEY)} starts or stops listening. Screen-share invisibility is not guaranteed.`; defaults give `Option+Shift+S` and `CommandOrControl+Shift+\` | same | (proven: src/main.ts:288) |
| recording | `Recording` | `Listening… ${listeningHint()}` (live STT) | red border/pill, pulsing dot | (proven: src/main.ts:780) |
| recording | `Recording` | `Recording… ${listeningHint()}` (file capture) | same | (proven: src/main.ts:833) |
| (hint) | — | `Press ${displayHotkey(HOTKEY)} to end the session.`, or `End the session from Meeting Copilot.` when unbound | — | (proven: src/main.ts:148-151) |
| transcribing | `Transcribing` | never sent by main | blue border, pulsing | (inferred: src/main.ts:122 — grep finds no sendState("transcribing")) |
| thinking | `Ask AI` | `Thinking…` | blue border, pulsing | (proven: src/main.ts:906) |
| thinking | `Thinking` | `Reading the screenshot…` | same | (proven: src/main.ts:954) |
| answer | `Ask AI` | streamed full text so far, then the final answer | blue border, no pulse | (proven: src/main.ts:911-915) |
| answer | `Reply` | screenshot answer (streamed), or `The request wasn't clear.` if empty | same | (proven: src/main.ts:956-959) |
| answer | `Reply` | `latestReply` on toggle / after recording stops | same | (proven: src/main.ts:765) |
| error | `Error` | `error.message`, e.g. `Could not register hotkey ${acc}. Close any app using the same shortcut.` | orange border/pill | (proven: src/main.ts:993-996) |
| error | `Error` | `Add your API keys in Meeting Copilot → Settings to get started.` | same | (proven: src/main.ts:982) |
| error | `Error` | `Add your transcription API key in Settings.` / `Allow microphone access in macOS System Settings → Privacy & Security.` | same | (proven: src/main.ts:811-814) |
| error | `Error` | `Stealth mode currently supports macOS only.` / `Configure an available stealth shortcut in Settings before enabling stealth mode.` | same | (proven: src/main.ts:268-269) |
| hidden | — | `""` (new chat while overlay hidden) | display none | (proven: src/main.ts:856) |

- `displayHotkey` only replaces `Alt+` with `Option+`, so the default hint reads `Press CommandOrControl+Shift+\ to end the session.` (proven: src/main.ts:140-142)

## 5. Reply area, auto-scroll, scroll IPC

- `showReply(v)`: no-op if `v` equals `#text.dataset.source` (dedupe). Otherwise it records `atBottom = scrollHeight - scrollTop - clientHeight < 32`, re-renders, then sets `scrollTop` to `scrollHeight` if it was at the bottom, else restores the previous `scrollTop`. (proven: src/overlay/overlay.js:25-39)
- Rendering: empty text clears `innerHTML`; otherwise `innerHTML = renderMarkdown(v)`; falls back to `textContent` if the renderer is missing or throws. The whole subtree is replaced on each update. (proven: src/overlay/overlay.js:31-37)
- `#text` collapses (`display:none`) when empty. (proven: src/overlay/overlay.css:321)
- `overlay-scroll` calls `#text.scrollBy({top: distance, behavior: "instant"})`. It scrolls only the reply, not the transcript. (proven: src/overlay/overlay.js:86)
- Transcript (`overlay-session`): it was near the bottom if within 32 px; it then sets `textContent = transcript || "Recognized speech will appear here."` and sticks to the bottom if it was near it. Plain text, `pre-wrap`. (proven: src/overlay/overlay.js:118-121)

## 6. Height measurement (fitWindow)

- Skipped while the card is hidden. In the next animation frame it temporarily sets `card.style.maxHeight = "none"`, reads `ceil(card.scrollHeight + 16)`, restores maxHeight and calls `copilot.resize(height)`. (proven: src/overlay/overlay.js:41-50)
- Triggers: every non-hidden render, action error, transcript toggle, `details#overlay-more` toggle, and session updates while the transcript is visible. (proven: src/overlay/overlay.js:82,122,128,140,163)
- The card has `max-height: calc(100vh - 20px)` and `margin: 10px 14px`, so content beyond the main-side cap (55% of the work area) scrolls inside `#text` (`flex:1; min-height:0; overflow-y:auto`). (proven: src/overlay/overlay.css:18-21,145-152; src/main.ts:609-612)
- The window is `scrollHeight+16` tall but the card's max-height leaves 20 px of margin, so the card is held about 4 px short of its natural height. That likely gives `#text` a constant ~4 px overflow and scrollbar while a reply is shown. (inferred: src/overlay/overlay.js:46 — 16 vs 20px margin arithmetic; not run in Chromium)
- The card width is 812 px (840 window minus 2×14 margin). (inferred: src/overlay/overlay.css:19 — horizontal margin 14px)

## 7. Session-driven controls (onSession)

- Mode `<select>` options are rebuilt only when `JSON.stringify(modes)` changes (`new Option(title, id)`); `select.value = mode` when set. (proven: src/overlay/overlay.js:104-110)
- `Protect` `aria-pressed` = `screenShareProtection`; the Screen checkbox `checked` = `useScreenContext`. (proven: src/overlay/overlay.js:111-112)
- Audio button: `Pause audio` while listening, `Resume audio` if a session started, else `Listen`. `End session` is hidden without `startedAt`; `Stop` is hidden unless `chatActive`. (proven: src/overlay/overlay.js:114-116)
- `busy` disables audio, end, send, new-chat and improve-solution. (proven: src/overlay/overlay.js:117)
- Clock: hidden without `startedAt`; `mm:ss` elapsed, minutes zero-padded to 2 and not wrapped at 60 (e.g. `75:03`); ticks every 1000 ms. (proven: src/overlay/overlay.js:94-124)

## 8. Renderer actions

- Click mapping: improve-solution, dashboard, audio, end, settings, modes, history, new-chat and screen-share-protection call `action(name)`. `Stop` sends `stop-chat`; `Hide widget` calls `dismiss()`. (proven: src/overlay/overlay.js:131-135)
- `overlayAction` returns `result !== false` (so `undefined` counts as success). On rejection it writes `error.message` into `#text` via `showReply` and refits, without changing the pill or status. (proven: src/overlay/overlay.js:126-129)
- Submit: `preventDefault`. If the question is blank and Screen is unchecked and there is no session, it just focuses the input. Otherwise it sends `chat(question, screen)` and clears the input only on success and only if the text did not change meanwhile. (proven: src/overlay/overlay.js:142-149)
- Screen checkbox change sends `screen-context(undefined, checked)`. (proven: src/overlay/overlay.js:151-153)
- Mode change sends `mode(value)`; on failure it reverts to `session.mode`. (proven: src/overlay/overlay.js:158-161)
- `overlay-ask-shortcut` calls `form.requestSubmit()`; `overlay-focus-composer` focuses the input; `overlay-new-chat` clears the input. (proven: src/overlay/overlay.js:154-156)
- Main sends ask-shortcut only when the overlay is visible, focused and not stealth; otherwise it may show the overlay, `focus()` it and send focus-composer. (proven: src/main.ts:239-255)
- Transcript toggle flips local `transcriptVisible` (not persisted), sets `aria-pressed`, and shows the transcript unless stealth. (proven: src/overlay/overlay.js:136-141)
- `Escape` keydown anywhere calls `dismiss()`. (proven: src/overlay/overlay.js:88-92)
- Clicking `improve-solution` sends `improve-solution`. (proven: tests/overlay-markdown.test.cjs:91-92)

## 9. Stealth visuals

- Renderer: header pill and chips plus `#text` only; no composer, toolbar or transcript; class `click-through` (cursor default; the drag handle becomes `no-drag`). (proven: src/overlay/overlay.js:76-81; src/overlay/overlay.css:59,276)
- Main on enable: content protection on, `setFocusable(false)`, `setIgnoreMouseEvents(true)`, hidden in Mission Control, then re-sends the state (or the stealth idle message if hidden). (proven: src/main.ts:273-289)
- Main on disable: protection reverts to `screenShareProtection`, focusable, accepts mouse events, re-sends the state. (proven: src/main.ts:299-309)
- Stealth throws on non-darwin, so on Windows the stealth chip still shows (`Alt+Shift+S` default, required) but toggling yields an `error` state. (proven: src/main.ts:268,316-317; src/settings-config.ts:28)

## 10. Markdown renderer (`renderMarkdown`, markdown.js)

- Block level: each line is checked in this order: blank, fence, rule, heading, quote, list, table, paragraph. (proven: src/overlay/markdown.js:118-169)
- Input is coerced with `String(source || "")`; `\r\n` becomes `\n` (a lone `\r` is kept); blank lines are skipped. (proven: src/overlay/markdown.js:115-120)
- Fence: a line of optional whitespace (`^\s*`) then three backticks opens it. Lang = first word after the backticks, stripped to `[a-zA-Z0-9_+-]`, max 24 chars (`c#` becomes `c`). The body is HTML-escaped and not dedented. Output is `<pre data-lang="x"><code>…</code></pre>`, with no `data-lang` when lang is empty. (proven: src/overlay/markdown.js:121-128; tests/overlay-markdown.test.cjs:44)
- Any later line starting with three backticks closes the fence, even ```` ```py ````. An unclosed fence takes the rest of the document. (proven: src/overlay/markdown.js:125-126; tests/overlay-markdown.test.cjs:52-54)
- `~~~` fences and 4-space indented code are not supported. (inferred: src/overlay/markdown.js:69 — only backtick fence regex)
- Rule: trimmed line of 3+ `-`, `*` or `_` only gives `<hr>`. `- - -` is a bullet, not a rule. (proven: src/overlay/markdown.js:74)
- Heading: `^(#{1,6})\s+(.+)$` gives `<hN>` with the inline-rendered, trimmed text. A leading space, `#NoSpace` and 7+ `#` become paragraphs; trailing `#`s are kept. (proven: src/overlay/markdown.js:131-133; tests/overlay-markdown.test.cjs:36)
- Setext headings are not supported: `Title\n---` gives `<p>Title</p><hr>`. (proven: src/overlay/markdown.js:77-79,164)
- Blockquote: consecutive `^\s*>` lines, merged across one blank line if the next line is also a quote. Each line becomes its own `<p>` after stripping `>` plus one optional space. No nesting: `>>` shows a literal `&gt;`, and block syntax inside is inline text. (proven: src/overlay/markdown.js:137-142; tests/overlay-markdown.test.cjs:42)
- Lists: bullet `^\s*[-*+]\s+\S`, ordered `^\s*\d+[.)]\s+\S`. Consecutive items of the same kind (blank lines between items are skipped) form one `<ul>`/`<ol>`. (proven: src/overlay/markdown.js:97-112,144-151; tests/overlay-markdown.test.cjs:40-41)
- Indentation is discarded, so nested lists flatten. `<ol>` has no `start` (numbers ignored). A non-item line ends the list and becomes a paragraph. Switching bullet/ordered starts a new list. (proven: src/overlay/markdown.js:94-112,146-149)
- Task items (unordered only): `[ ]`/`[x]`/`[X]` plus whitespace give `<li class="task">` / `<li class="task done">` with the marker removed. In `<ol>` the marker is literal text. (proven: src/overlay/markdown.js:86-92; tests/overlay-markdown.test.cjs:40)
- Table: a row matching `^\s*\|.+\|\s*$` followed by a separator of 2+ columns of `:?-{3,}:?` (leading/trailing pipe optional). Body rows continue while lines start and end with `|`. Output: `<div class="table-wrap"><table><thead><tr><th>…</th></tr></thead><tbody><tr><td>…</td></tr></tbody></table></div>`. (proven: src/overlay/markdown.js:153-161; tests/overlay-markdown.test.cjs:43)
- Cells are split on every `|`, including inside backticks, and trimmed. Rows are not normalized to the header column count; alignment colons are ignored. One-column tables fall through to a paragraph. (proven: src/overlay/markdown.js:76-82,157-159)
- A table cannot interrupt a paragraph: `isBlockStart` omits tables, so `Here:\n| a | b |\n| --- | --- |` renders as one `<p>` with `<br>`s. (proven: src/overlay/markdown.js:77-79)
- Paragraph: consecutive non-blank, non-block-start lines, each inline-rendered and joined with `<br>`, so every newline is a hard break. Headings, quotes, lists, fences and rules interrupt paragraphs. (proven: src/overlay/markdown.js:163-169)
- Blocks are concatenated with no separator. (proven: src/overlay/markdown.js:171)

- Inline: text is scanned left to right and the first match at each index wins, in this order: `***`, `**`/`__`, backtick, `*`, image, link, literal char. (proven: src/overlay/markdown.js:16-65)
- `***x***` gives `<strong><em>`, if a closing `***` exists later on the same line. (proven: src/overlay/markdown.js:17-24; tests/overlay-markdown.test.cjs:38)
- `**x**` or `__x__` gives `<strong>` (recursive inner), with the closer matched to the opener. (proven: src/overlay/markdown.js:25-33; tests/overlay-markdown.test.cjs:37)
- `` `x` `` gives `<code>` with escaped, unformatted content up to the next backtick. Double backticks produce empty `<code></code>` pairs; an unclosed backtick is literal. (proven: src/overlay/markdown.js:34-41)
- `*x*` gives `<em>` if a closer exists, the inner text is non-empty with no newline, and the char after the opener is not a space or `*`. Intraword `2*3*4` italicizes; a space before the closer is allowed. (proven: src/overlay/markdown.js:42-50; tests/overlay-markdown.test.cjs:39)
- `_x_` is not italic, and `~~x~~` is not strikethrough. (inferred: src/overlay/markdown.js:25 — only `__` and `*` handled)
- Image `![alt](…)` outputs only the escaped alt text; no `<img>`. (proven: src/overlay/markdown.js:51-56; tests/overlay-markdown.test.cjs:48-49)
- Link `[text](http(s)://url)` gives `<span class="md-link">text</span>`: the URL is dropped, there is no `<a>`/`href`, and it is not clickable. (proven: src/overlay/markdown.js:57-62; tests/overlay-markdown.test.cjs:45)
- Non-http links (e.g. `javascript:`), titled links, and URLs containing `)` or whitespace stay literal or partial. Bare URLs and `<url>` are not linked. (proven: src/overlay/markdown.js:57; tests/overlay-markdown.test.cjs:46)
- Every other char is escaped with `& < > " '` mapped to `&amp; &lt; &gt; &quot; &#39;`. Raw HTML is always shown as text, existing entities are double-escaped, and there are no backslash escapes (`\*x\*` gives `\<em>x\</em>`). (proven: src/overlay/markdown.js:6-10; tests/overlay-markdown.test.cjs:47-49)
- Inline formatting applies inside headings, list items, quote lines and table cells; spans never cross a line. (proven: src/overlay/markdown.js:133-168)

## 11. CSS metrics (effective values after the override block at css:287+)

| Selector / part | Effective value | Evidence |
|---|---|---|
| Palette vars | `--ink #f0eeec`, `--muted #b4afab`, `--accent #61b9ed`, `--line rgba(255,255,255,.09)` | (proven: src/overlay/overlay.css:288) |
| Font | `-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", sans-serif` (Segoe UI on Windows); `color-scheme: dark` | (proven: src/overlay/overlay.css:2-3) |
| html/body | transparent, `overflow:hidden`, `height:100%`; global reset margin/padding 0, border-box | (proven: src/overlay/overlay.css:10-16) |
| `.card` | margin `10px 14px`, `max-height calc(100vh - 20px)`, radius `18px`, `min-height 0`, flex column | (proven: src/overlay/overlay.css:18-29,289) |
| `.card::before` (bg) | `linear-gradient(135deg,#434141,#343333)`, border `1px #ffffff24`, shadow `0 12px 30px #0005, inset 0 1px #ffffff0d`; opacity = bg-opacity | (proven: src/overlay/overlay.css:31-45,290) |
| `.card::after` | hidden | (proven: src/overlay/overlay.css:291) |
| Status border: recording | `rgba(255,96,96,.45)` + shadow `inset 0 1px 0 rgba(255,180,180,.2), 0 22px 50px rgba(0,0,0,.42)` (beats the override by specificity) | (proven: src/overlay/overlay.css:61-64) |
| Status border: transcribing/thinking/answer | `rgba(142,171,255,.42)` | (proven: src/overlay/overlay.css:65-69) |
| Status border: error | `rgba(255,176,92,.5)` | (proven: src/overlay/overlay.css:70) |
| `.row` header | flex, space-between, nowrap, gap `7px`, padding `7px 12px`, bottom border `1px #ffffff08`, opacity = text-opacity | (proven: src/overlay/overlay.css:72-81,292) |
| `.drag-handle` | `16px`, padding `0 4px`, muted, `cursor:grab`, app-region drag | (proven: src/overlay/overlay.css:275,293) |
| `.pill` | `9px`, weight 500, no uppercase, letter-spacing 0, padding `3px 6px`, no border, transparent, color `#e6e8f2`, radius 999px, gap 7px | (proven: src/overlay/overlay.css:83-96,294) |
| Pill dot | `4x4` circle, `currentColor`, no glow; pulses opacity .35 @50% over 1.2s for recording/transcribing/thinking | (proven: src/overlay/overlay.css:98-119,295) |
| Pill by status | recording `#ffd4d4`/`rgba(220,50,50,.28)`; transcribing+thinking `#d7e6ff`/`rgba(92,133,255,.28)`; answer `#e7eeff`/`rgba(142,171,255,.18)`; error `#ffe0c2`/`rgba(200,110,20,.3)` | (proven: src/overlay/overlay.css:107-111) |
| `.shortcuts` / chip | flex:1, right-aligned, wrap, gap 4px; chip `8px`, padding `2px 4px`, gap 3px, radius 4px, transparent, text `#d5d9e6`, label muted | (proven: src/overlay/overlay.css:121-134,296-297) |
| `kbd` | `9px` weight 500, bg `#ffffff10`, border `1px #ffffff08`, padding `1px 3px`, radius 4px, ink, `-apple-system, BlinkMacSystemFont, sans-serif` | (proven: src/overlay/overlay.css:135-142,298) |
| `.text` | padding `15px 18px`, flex 1, min-height 0, `overflow-y:auto`, scrollbar 10px, thumb `rgba(255,255,255,.22)` pill, opacity = text-opacity | (proven: src/overlay/overlay.css:145-159,323) |
| `.markdown` | `14px`/`1.65`, weight 450, ink, `overflow-wrap:anywhere` | (proven: src/overlay/overlay.css:161-168,322) |
| p / headings | p margin `0 0 .75em`; h* weight 650, ls -0.03em, lh 1.25, margin `.85em 0 .4em`; h1 1.45em, h2 1.22em, h3 1.08em (h1-h3 `#fff`), h4-6 1em `#d5dcf4` | (proven: src/overlay/overlay.css:171-182,325) |
| lists | margin `.15em 0 .85em`, padding-left 1.25em; li margin .28em; marker accent; task li no bullet, `☐`/`☑` accent prefix, done li muted | (proven: src/overlay/overlay.css:183-269) |
| strong / em / link | strong 680 white; em italic `#e7ebf8`; `.md-link` accent underline offset 2px | (proven: src/overlay/overlay.css:186-192) |
| inline code | `"SF Mono", ui-monospace, Menlo, monospace` .84em, bg `rgba(255,255,255,.08)`, border `rgba(255,255,255,.06)`, radius 6px | (proven: src/overlay/overlay.css:193-200) |
| pre | bg `rgba(0,0,0,.38)`, border `rgba(255,255,255,.08)`, radius `8px`, padding `12px 14px`, x-scroll; lang label 10px 650 uppercase muted, 8px below; code `white-space:pre`, lh 1.5 | (proven: src/overlay/overlay.css:201-227,324) |
| blockquote / hr | quote: left border 3px accent, padding-left 12px, `#d7deef`; hr 1px fading gradient, margin .9em | (proven: src/overlay/overlay.css:228-240) |
| table | 100% width, .92em, cells `7px 9px` with 1px `rgba(255,255,255,.1)` borders; th bg `rgba(142,171,255,.14)`; even body rows `rgba(255,255,255,.03)` | (proven: src/overlay/overlay.css:241-254) |
| composer | padding `14px 16px`, gap 10px, bg `#ffffff0c`; input 16px weight 400, transparent, placeholder `#d2ceca80`; buttons 34x34 radius 10 bg `#ffffff16` 23px; Stop 11px | (proven: src/overlay/overlay.css:299-304) |
| toolbar | nowrap (wraps when More is open), gap 10px, padding `10px 14px`, 11px; buttons transparent, padding `6px 7px`, radius 7, `#dbd7d3`, hover `#ffffff10`, pressed `#a6d4f3` on `#67b6e818`, disabled .55, focus outline 2px accent | (proven: src/overlay/overlay.css:277-283,305-308) |
| toolbar parts | `.widget-controls` margin-left auto, gap 3px; mode select 120px, bg `#ffffff0a`; checkbox 12px accent `#79bbdf`; More summary bg `#ffffff09`; open panel inline, bg `#262525`, radius 8 | (proven: src/overlay/overlay.css:310-333) |
| transcript | 12px, `pre-wrap`, min 32 / max 160px height, top border `--line`, plus `.text` padding/scroll | (proven: src/overlay/overlay.css:284,326) |
| reduced motion | all animations/transitions off | (proven: src/overlay/overlay.css:271-273) |

## 12. Quirks / likely bugs

- Two-layer CSS: the "desktop reference" block (css:287+) restyles everything, but the old status `::before` and pill rules win on specificity. So the busy and answer states get the old blue tint, and recording brings back the large old shadow. (proven: src/overlay/overlay.css:61-117)
- `transcribing` exists in the type, labels and CSS but is never emitted. (inferred: src/main.ts:122 — no call site in grep)
- Shortcut chips always show macOS glyphs (`CommandOrControl` shows as `⌘` even on Windows), while the text hints show raw accelerators (only `Alt+` becomes `Option+`). (proven: src/overlay/overlay.js:11)
- Links are inert `<span>`s and images are reduced to alt text. Tables cannot follow a paragraph line directly; `2*3*4` italicizes; there are no backslash escapes. (proven: src/overlay/markdown.js:51-79)
- `overlay-action` returns `undefined` in stealth and for most actions, which the renderer counts as success. Action errors overwrite `#text` with the invoke rejection message (Electron prefixes `Error invoking remote method 'overlay-action': `) while the pill keeps its status. (inferred: src/overlay/overlay.js:127-128 — Electron invoke error format)
- Window height uses `+16` against a 20 px vertical card margin, leaving about a 4 px squeeze. (inferred: src/overlay/overlay.js:46 — see §6)
- `CopilotApi` in types.ts declares only 4 of the 9 preload methods. (proven: src/types.ts:19-24)
- The brand `<img>` sets `opacity: var(--text-opacity)` inside a toolbar that already has it, so its effective opacity is squared. (proven: src/overlay/overlay.css:335)
- `#overlay-improve-solution` has no CSS rule, so it renders as a default UA button stretched across the flex column. (inferred: src/overlay/overlay.css:1 — no selector targets it)
- On Windows, the stealth chip is shown but stealth always errors (`Stealth mode currently supports macOS only.`). (proven: src/main.ts:268)
- Dead CSS: `.card:has(.widget-more[open]){margin-bottom:85px}` is overridden to `10px`, and the toolbar `input:not([type="checkbox"])` rules match no element (the only toolbar input is the checkbox). (proven: src/overlay/overlay.css:278,282,319,331)
