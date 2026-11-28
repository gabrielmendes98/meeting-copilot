# Meeting history, meeting modes and context library spec
Sources: `src/meeting-history.ts`, `src/meeting-modes.ts`, `src/context-files.ts`, `src/context-extraction.ts`, the matching IPC handlers in `src/main.ts`. Fixtures: `rust/parity/fixtures/{history,meeting_modes,bounded_text,agent_requests}.json`.
Recorded 2026-11-28 from branch rust-app.

Tags: `proven` = code read or recorded fixture case (`fixture <file>#"<name>"`); `inferred`; `unknown`. Nested bullets and numbered steps inherit the tag of the line that introduces them.

## 1. `boundedText(input, max, label, optional = false)`

- It throws when the input is not a string, **or `input.length > max` before trimming**, or (when required) it is blank after trimming. On success it returns `input.trim()`. (proven: src/meeting-history.ts:16-21; fixture bounded_text.json#"length checked before trim")
- Errors: required gives ``<label> must contain between 1 and <max> characters.``; optional gives ``<label> must contain at most <max> characters.``. `max` is printed without separators (`120000`). (proven: src/meeting-history.ts:18; fixture bounded_text.json#"max + 1 optional")
- Length counts UTF-16 units. JS `trim()` removes NBSP, U+3000 and BOM but not ZWSP. (proven: fixture bounded_text.json#"81 astral chars in 160", #"BOM is trimmed", #"zero-width space is not whitespace")
- Uses:
  - `Title` 160 and `Notes` 120,000 (optional) for history;
  - `Mode name` 60 and `Mode instructions` 8,000 (optional) for modes;
  - `Question` 4,000 for chat (optional during a session or with the screen);
  - `Search` 300 (optional) for history search.
  (proven: src/meeting-history.ts:66-67; src/meeting-modes.ts:185-186; src/main.ts:489,532,575)

## 2. Meeting history (`<userData>/meetings/<uuid>.json`)

- Record: `{id, title, startedAt, endedAt, transcript, notes}`, written as compact `JSON.stringify` in that key order. Writes go through `<file>.<uuid>.tmp` (flag `wx`) plus a rename; the temp file is removed in `finally`. (proven: src/meeting-history.ts:5-12,23-32,44-50; fixture history.json#"add trims transcript and titles with the local date")
- Ids must match `^[\da-f]{8}(?:-[\da-f]{4}){3}-[\da-f]{12}$`, lower-case only; otherwise `Invalid meeting identifier.`. This blocks path traversal. (proven: src/meeting-history.ts:37-42; fixture history.json#"get(upper-case)", #"get(path traversal)")
- `add(startedAt, transcript)`: (proven: src/meeting-history.ts:44-52; fixture history.json#"add at epoch" — `engineDependent`)
  - a new random UUID;
  - title ``Meeting · ${new Date(startedAt).toLocaleString(undefined, {dateStyle:"medium", timeStyle:"short"})}``, in the process locale and time zone (en-US gives `Nov 14, 2023, 7:13 PM`, with ICU's narrow no-break space before `PM`);
  - `endedAt = Date.now()`, transcript trimmed, `notes: ""`.
- `get(id)`: a missing file gives `Meeting is no longer in history.`. Other errors (malformed JSON, `EISDIR`) propagate raw, and the content is not validated. (proven: src/meeting-history.ts:54-62; fixture history.json#"get(malformed file)")
- `edit(id, title, notes)`: it runs `get` first, so a missing meeting is reported before a bad title. Then it applies `boundedText` to the title (160) and notes (120,000, optional), rewrites the file, and returns the meeting. (proven: src/meeting-history.ts:64-70; fixture history.json#"edit invalid title on missing meeting reports missing first")
- `delete(id)` validates the id, then `rm -f`; a missing file is silent. (proven: src/meeting-history.ts:72-74; fixture history.json#"delete missing is silent")
- `list(query = "")`: (proven: src/meeting-history.ts:76-94; fixture history.json#"list(\"\")")
  - A missing directory gives `[]`.
  - Only regular files ending in `.json` are considered; each goes through `get(name without .json)`, and any throw skips the file.
  - Terms are `query.toLocaleLowerCase().split(/\s+/)` without blanks. Every term must be a substring of the lower-cased `title\nnotes\ntranscript`; there is no accent folding (`reunion` does not match `Réunion`).
  - Items are `{id, title, startedAt, endedAt, hasNotes: Boolean(notes)}`, sorted by `startedAt` descending.
  (proven: fixture history.json#"list(\"reunion\")", #"list(\"review\\n\\tsystem\")")
- Quirk: the item `id` comes from the file **contents**, not the file name. A file `A.json` containing `id: "x"` is listed as `x`, and `get("x")` then fails. (proven: src/meeting-history.ts:83,88; fixture history.json#"list(\"Content id\")")
- `markdown(id)` = `[# title, ISO startedAt, "## Notes", notes, "## Transcript", transcript, ""].join("\n\n")`. The output ends with `\n\n`, and empty notes give four newlines between the headings. (proven: src/meeting-history.ts:96-99; fixture history.json#"markdown(Pricing sync)")
- IPC: (proven: src/main.ts:530-559)
  - `app-history-list` applies `boundedText(query, 300, "Search", true)`, so the query is trimmed.
  - `edit` and `delete` reject while busy: `Wait for the current action to finish.`
  - `export`: with `copy === true` it writes the Markdown to the clipboard. Otherwise it opens a save dialog with the default name `title`, where characters outside `[\p{L}\p{N} ._-]` become spaces (trimmed; `Meeting` when empty) plus `.md`.

## 3. Meeting modes (`<userData>/meeting-modes.json`)

- **Built-ins**:
  - 11 modes in this order: `general`, `interview`, `behavioral-interview`, `coding-interview`, `system-design`, `case-interview`, `recruiter-screen`, `sales`, `recruiting`, `team-meet`, `lecture`.
  - Each has `title`, `icon`, `description` and verbatim `instructions`; the six modes `interview` through `recruiter-screen` also have `group: "Looking for work"`. All get `referenceIds: []`.
  - The full objects are in fixture meeting_modes.json#"list() on a fresh install".
  (proven: src/meeting-modes.ts:9-125)
- Legacy `technical` mode (no icon, group or referenceIds) can be selected and resolved, but is listed only while it is the saved selection. `meeting` is an alias of `team-meet` in `load` and `choose`. (proven: src/meeting-modes.ts:127-132,159,170; fixture meeting_modes.json#"saved \"technical\" selection keeps the legacy mode listed")
- File: `{selected, custom: MeetingMode[]}` plus any extra keys found at load, which are kept by later writes. The default is `{selected:"general", custom:[]}`. (proven: src/meeting-modes.ts:133-153; fixture meeting_modes.json#"extra saved fields are preserved by choose")
- `load()`: (proven: src/meeting-modes.ts:140-148; fixture meeting_modes.json#"JSON null")
  - A missing file keeps the defaults.
  - `custom` not an array throws `Cannot read saved meeting modes.`.
  - JSON and type errors propagate (main.ts reports them as `Saved meeting modes could not be loaded.`, src/main.ts:1023).
- `list()` = `{selected: active().id, modes: [...builtIns (+technical), ...custom]}`, each mode with `builtIn: true` or `false`. (proven: src/meeting-modes.ts:155-163)
- `active()` = the mode whose id equals `selected`, among built-ins, legacy and custom; else `general`. An unknown saved id is therefore shown as `general`, but the file keeps the stale id. (proven: src/meeting-modes.ts:165-167; fixture meeting_modes.json#"unknown saved selection falls back to general")
- `choose(id)`: canonicalize, then require an existing id (case-sensitive), else `Unknown meeting mode.`; then write. (proven: src/meeting-modes.ts:169-173)
- `save(id, title, instructions, references?)`, checks in this order: (proven: src/meeting-modes.ts:175-190; fixture meeting_modes.json#"create, edit, references and order", #"save error paths")
  1. `id` must be exactly `null` (create) or an existing custom id, else `Only custom modes can be edited.` (`undefined` and built-in ids fail).
  2. `references`, when not `null`/`undefined`, must be an array of at most 1,000 non-empty strings of at most 100 units each, else `Invalid mode reference files.`.
  3. The title goes through `boundedText(60)`, the instructions through `boundedText(8000, optional)`.
  4. `referenceIds`: an array gives the de-duplicated array; `null` gives `undefined` (meaning all documents); `undefined` keeps the existing value.
  5. The mode is written as `{id, title, instructions, referenceIds}`: no icon, group or description, and `referenceIds` is omitted from JSON when undefined.
  6. It is moved to the **end** of `custom` and becomes selected.
- `remove(id)`: only custom ids, else `Only custom modes can be deleted.`. Removing the selected mode selects `general`. (proven: src/meeting-modes.ts:192-198; fixture meeting_modes.json#"remove")
- IPC `app-mode-update(action, …)`: `choose`, `save` or `delete`, else `Unknown mode action.`; it returns `list()`. The overlay `mode` action calls `choose` and broadcasts `app-mode-changed`. (proven: src/main.ts:521-529,1077-1081)
- Effect on prompts: built-ins (`referenceIds: []`) send notes but no documents. A custom mode saved with `null` sends all documents; one with ids sends only those. See `prompts-and-requests.md` §3. (proven: src/meeting-modes.ts:125; src/context-files.ts:67-71)

## 4. Context library (`<userData>/context-files.json`, `context-text.json`)

- An entry is `{id, name, path, size, addedAt, text?, error?}`, stored as pretty JSON (2 spaces) through `.tmp` plus a rename. The notes are stored as a JSON string. (proven: src/context-files.ts:7-17,30-36)
- `listContextFiles()` strips `path` and `text` and adds `available = !error && (text !== undefined || exists(path))`. (proven: src/context-files.ts:18-20)
- `saveContextText(text)`: a non-string gives `Invalid context text.`. The size check counts the stored document texts plus the new text against 120,000: `Context exceeds 120,000 characters. Remove documents or shorten the text before saving.`. It returns the untrimmed text. (proven: src/context-files.ts:25-37)
- `addContextFiles` (dialog `Add meeting context`, multi-select, extensions from `CONTEXT_EXTENSIONS`): (proven: src/context-files.ts:38-62; tests/context.test.cjs)
  - A path already in the library is skipped.
  - Otherwise it extracts the text, stats the size, and checks the total.
  - A failure stores the entry with `error = message` and no text, so it shows up as unavailable.
  - It re-reads the library before appending (race guard).
- `removeContextFile(id)` filters the entry out and returns the list. The IPC rejects a non-string id with `Invalid file.`, and import during stealth with `Turn off stealth mode before importing documents.`. (proven: src/context-files.ts:79-82; src/main.ts:590-591)
- Extraction (`extractContextDocument`): (proven: src/context-extraction.ts:6-12,109-134)
  - Extensions: `pdf docx pptx txt md csv json js jsx ts tsx py java c cpp h hpp cs go rs rb sh sql html css yaml yml xml swift kt`; anything else gives `Unsupported document format.`.
  - Not a regular file: `Choose a document file.`. Larger than 20 MB: `Documents must be 20 MB or smaller.`.
  - Text formats need strict UTF-8 without NUL, else `Use a UTF-8 text document.`.
  - The result is trimmed. Empty gives `No readable text found. Scanned PDFs need OCR before importing.`; over 120,000 characters gives `Document exceeds the 120,000-character context limit.`.
- DOCX: `word/document.xml` must exist (`Invalid DOCX: no document content found.`). The parts `document`, `header*`, `footer*`, `footnotes` and `endnotes` are read in sorted order. `w:t` gives text, `w:tab` gives `\t`, `w:br`/`w:cr` give `\n`, `w:del` is skipped, and each `p` gives `\n`. Parts are joined with `\n`. There is a 20 MB expansion cap and DOCTYPE is rejected. (proven: src/context-extraction.ts:75-107)
- PPTX: slides follow the `presentation.xml` `sldId` order through the relationships. External and non-slide relationships are ignored, and targets must resolve to `ppt/slides/*.xml`. Each non-empty slide becomes ``Slide <n>\n<text>``, joined by blank lines; slides without text are skipped but still count toward `n`. Error messages: `Invalid PPTX: missing <name>.`, `Invalid PPTX slide relationship.`, `Invalid PPTX: no slides found.`, `Invalid PPTX: unresolved slide relationship.`, `Expanded PPTX content exceeds 20 MB.`, `PPTX XML must not contain a document type declaration.`. (proven: src/context-extraction.ts:15-73)
- PDF uses `pdf-parse` `getText({pageJoiner: ""})`. The port needs an equivalent extractor, and exact whitespace parity is unlikely. (proven: src/context-extraction.ts:117-121; inferred — library-specific output)

## 5. Quirks

- History ids in list results can be invalid ids (taken from the contents), and a meeting file with a wrong `startedAt` type sorts as `NaN`. (proven: src/meeting-history.ts:88,93; inferred for NaN — not recorded)
- Editing a custom mode reorders it to the end of the list. (proven: fixture meeting_modes.json#"create, edit, references and order")
- `boundedText` measures before trimming, so padded input can fail at the limit even though the trimmed result is shorter (`"  a  "` with max 3 fails; `" abc "` with max 5 passes). (proven: fixture bounded_text.json#"length checked before trim", #"padded exactly max")
- Context ids, history ids and mode ids all come from `crypto.randomUUID()`; history ids must stay lower-case v4-shaped to pass the id regex. (proven: src/meeting-history.ts:38,46; src/meeting-modes.ts:184; src/context-files.ts:46)
