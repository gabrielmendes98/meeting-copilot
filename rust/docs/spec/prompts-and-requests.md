# Prompts and agent requests spec
Sources: `src/agent.ts`, `src/providers/types.ts`, `src/providers/service.ts`, `src/context-files.ts` (`getAgentContext`), and the call sites in `src/main.ts`. Fixture: `rust/parity/fixtures/agent_requests.json` (57 cases, byte-exact `instructions` and `text`).
Recorded 2026-11-28 from branch rust-app.

Tags: `proven` = code read or recorded fixture case; `inferred`; `unknown`. Fixture cases are cited by name after `fixture agent_requests.json#`. Nested bullets and numbered steps inherit the tag of the line that introduces them.

## 1. Request shape

- `AgentRequest = { instructions: string; text?: string; signal?: AbortSignal; images?: {data: base64, mimeType}[] }`. Each request is self-contained; providers keep no history. (proven: src/providers/types.ts:1-7)
- Own-property order differs by builder:
  - `askWithContext`: `instructions, text, signal, images`, where `signal` and `images` may be `undefined`;
  - screenshots: `instructions, text, images`, where `text` may be `undefined`;
  - notes: `instructions, text`.
  (proven: src/agent.ts:66-70,113-124,132-140; fixture agent_requests.json#"question only")
- All requests go through the single module-level `AgentService`; `resetAgent()` disposes it and creates a new one. (proven: src/agent.ts:46-51)

## 2. Prompt constants (verbatim in `src/agent.ts`; copy, do not retype)

| Constant | Lines | Used by |
|---|---|---|
| `CONTEXT_RULES` (starts with `\n\n`) | 7-10 | appended to screenshot instructions only when reference context is non-empty (proven: src/agent.ts:67) |
| `CODING_RESPONSE_RULES` (exported) | 12-19 | screenshots always; chat unless `archive` (proven: src/agent.ts:67,117) |
| `SCREENSHOT_PROMPT` | 21-30 | `askFromScreenshot` (proven: src/agent.ts:79) |
| `FULL_SCREENSHOT_PROMPT` | 32-44 | `askFromFullScreenshot` (proven: src/agent.ts:88) |
| chat preamble `You are a real-time desktop copilot. …` | 115 | `askWithContext` (proven) |
| archive rule `Use only the saved meetings as evidence. Identify the meeting title when citing it.` | 116 | `archive: true` (proven) |
| smart rule `For technical work, verify assumptions and mention relevant edge cases.` | 118 | `smart: true` (proven) |
| empty-question rule `Answer the latest actionable question from the screen or meeting transcript. …` | 119 | `question` falsy (proven) |
| notes section prompt `Write concise Markdown meeting notes with Summary, Decisions, Action items and Open questions. …` | 133 | each section (proven) |
| notes combine prompt `Combine these meeting note sections into one Markdown document. …` | 139 | multi-section only (proven) |
| `responseLanguage()` = `\nWrite the response in <Language> unless the user explicitly asks for a different language.` | 95-97 | chat and notes, **not** screenshots (proven; fixture agent_requests.json#"askFromScreenshot: OUTPUT_LANGUAGE does not apply") |

- `CODING_RESPONSE_RULES` contains typographic quotes (`“Improve solution”`) and the screenshot prompts contain an em dash (`B — the derivative…`). Byte-exact ports must keep these UTF-8 characters. (proven: src/agent.ts:18,25,38)

## 3. `askWithContext(input, onText)`

Input: `{ question, transcript?, history?, mode?, referenceIds?, screenshot?, archive?, smart?, signal? }`. (proven: src/agent.ts:101-104)

- **Reference context**: `archive ? "" : await getAgentContext(referenceIds)`. When `archive` is set, references are never read, even if ids are given. (proven: src/agent.ts:105; fixture agent_requests.json#"archive keeps the whole transcript, ignores mode, references and coding rules")
- **Screenshot**: if `input.screenshot` (a path) is set, its bytes are read and become one `image/png` image. (proven: src/agent.ts:106,123; fixture agent_requests.json#"screenshot attached")
- **Payload**, serialized as `text = JSON.stringify(payload)`, with keys in this order. Keys whose value is `undefined` are omitted by `JSON.stringify`. (proven: src/agent.ts:107-112,121)
  1. `question`: always present, even `""`.
  2. `conversation`: present when `history` is defined (`[]` serializes as `[]`). It keeps the last 8 turns, each mapped to `{question, answer: answer.slice(0, 24000)}`; extra fields are dropped. (proven: fixture agent_requests.json#"history 10 turns keeps last 8", #"history empty array", #"history extra fields are dropped")
  3. `transcript`: `archive ? transcript : transcript?.slice(-80000)`. `""` is kept. (proven: fixture agent_requests.json#"empty transcript string is kept")
  4. `reference`: `reference || undefined`, so an empty context omits the key. (proven: fixture agent_requests.json#"question only")
- **Instructions** are the non-empty entries joined with `\n`, then `responseLanguage()`: (proven: src/agent.ts:114-120)
  1. the chat preamble;
  2. `archive ? archive rule : mode` (an empty or undefined mode drops out);
  3. `archive ? "" : CODING_RESPONSE_RULES`;
  4. the smart rule if `smart`;
  5. the empty-question rule if `!question`.
- Screenshot and chat instructions differ: chat never appends `CONTEXT_RULES`. The reference text instead travels inside the JSON payload, which starts with the line `Reference context (JSON sources):`. (proven: src/agent.ts:105-121; fixture agent_requests.json#"references: all documents and notes")
- `signal` is passed through for cancellation; `images` is `undefined` without a screenshot. (proven: src/agent.ts:122-123)
- JSON escaping is `JSON.stringify`: `"` `\\` `\n` `\t` and control characters as `\u0007`; U+2028, `</script>` and non-ASCII characters are raw. (proven: fixture agent_requests.json#"JSON escaping of quotes, newlines, U+2028, html and emoji")

### Call sites (main.ts)

- **Live chat** (`runChat`) passes:
  - `question`;
  - `transcript: sessionStartedAt !== null ? liveTranscript.slice(contextStartsAt) : undefined`;
  - `history: conversation`;
  - `mode` and `referenceIds` from `modes.active()`;
  - the optional screen capture, `smart`, and an abort signal.
  (proven: src/main.ts:907-911)
- `improveSolution` calls `runChat` with a fixed question (`Improve the previous programming solution. …`), `useScreen=false`, `smart=true`. It throws `Ask for a solution first.` when there is no conversation. (proven: src/main.ts:884-888)
- After an answer, `conversation` keeps 16 turns (`slice(-15)` plus the new one); a falsy question is stored as `Ask about my screen` or `Ask about this session`. The request itself sends only the last 8. (proven: src/main.ts:914; src/agent.ts:109)
- **History chat** (`app-history-ask`):
  - Builds `transcript` as a JSON string of up to 8 meetings, `[{title, date: ISO, transcript, notes}]`.
  - With one meeting, the transcript is cut to 75,000 units and the notes to 20,000; with several, to 7,000 and 2,000.
  - It then calls `askWithContext({question, transcript, archive: true})`.
  (proven: src/main.ts:572-586)
- Built-in modes carry `referenceIds: []`, so in a built-in mode live chat and screenshots send **only the user notes**, never library documents. Custom modes saved with `null` references send all documents. (proven: src/meeting-modes.ts:125,182; src/context-files.ts:67,71; fixture agent_requests.json#"references: empty selection keeps notes only")

## 4. `askFromScreenshot` / `askFromFullScreenshot(pngPath, onText, referenceIds?, modeInstructions?)`

- They read the PNG synchronously (a missing file throws Node's `ENOENT…` message), then build the context. (proven: src/agent.ts:64-65; fixture agent_requests.json#"askFromScreenshot: missing file")
- `instructions = [modeInstructions, PROMPT, CODING_RESPONSE_RULES].filter(Boolean).join("\n\n") + (context ? CONTEXT_RULES : "")`. (proven: src/agent.ts:67; fixture agent_requests.json#"askFromFullScreenshot: mode with context")
- `text = context || undefined`: the raw reference block (`Reference context (JSON sources):\n[...]\n\n`), not JSON-wrapped. (proven: src/agent.ts:68; fixture agent_requests.json#"askFromScreenshot: with all references")
- There is exactly one image, `image/png`. There is no output-language line. (proven: src/agent.ts:69)
- main.ts passes the active mode's `referenceIds` and `instructions`. (proven: src/main.ts:955-956)
- A screenshot answer joins the chat history as `{question: "Solve the problem in my screenshot", answer}`, again capped at 16 turns, so a later chat or `improveSolution` sees it. (proven: src/main.ts:958)

## 5. Reference context (`getAgentContext(referenceIds?)`)

1. Reads `context-files.json` and the trimmed `context-text.json` notes. (proven: src/context-files.ts:65-68)
2. `selected = referenceIds === undefined ? null : new Set(ids)`. Files with `error`, or not selected, are skipped. A file uses its `text` snapshot, or is extracted from `path` for legacy entries; an extraction failure throws `Could not read context document "<name>". Remove it and import it again.` (proven: src/context-files.ts:67-74; fixture agent_requests.json#"references: missing legacy file")
3. The size check counts the sum of document text lengths plus the notes; over 120,000 it throws `Context exceeds 120,000 characters. Remove documents or shorten the text before saving.` (proven: src/context-files.ts:25-29,75; fixture agent_requests.json#"references: context over 120000 characters")
4. Notes are appended last as `{name: "User notes", text}`. The result is `Reference context (JSON sources):\n${JSON.stringify(sources)}\n\n`, or `""` when there are no sources. (proven: src/context-files.ts:76-77)

## 6. `generateMeetingNotes(transcript)`

- Splits with `/[\s\S]{1,60000}/g`: 60,000 UTF-16 units per section. `""` yields no sections, no request, and the result `""`. (proven: src/agent.ts:129,137; fixture agent_requests.json#"empty transcript: no request, empty result")
- Each section is sent sequentially as `{instructions: notes prompt + responseLanguage(), text: JSON.stringify({transcript: section})}`, with no images and no signal. (proven: src/agent.ts:131-136)
- With exactly one section, its answer is returned **untrimmed and unchecked**. With more, one more request is sent: `{instructions: combine prompt + responseLanguage(), text: JSON.stringify({notes})}`, with the answers in order (empty answers kept). (proven: src/agent.ts:137-141; fixture agent_requests.json#"60001 units: two sections, empty section answers are kept")
- Callers:
  - `archiveSession` at session end: runs only when the transcript is non-empty and the agent key is set; failures are logged, not shown.
  - `app-history-notes`: throws `The provider did not return notes.` on an empty result.
  (proven: src/main.ts:91-107,561-571)

## 7. Port hazards

- UTF-16 cuts: `answer.slice(0, 24000)`, `transcript.slice(-80000)`, the 60,000 sectioning and the history-chat cuts (75,000/20,000/7,000/2,000) count UTF-16 units and can split a surrogate pair. `JSON.stringify` then emits `\ud83d`-style escapes, which Rust `String`/serde cannot produce. Choose and document a boundary policy. (proven: fixture agent_requests.json#"history answers cut to 24000 UTF-16 units (astral char split at the cut)", #"transcript over 80000 keeps the last 80000 units (astral char split at the cut)", #"130000 units: three sections plus a combining request (astral char split at 60000)")
- Archive mode sends the full transcript with no 80,000 cap. main.ts pre-caps it at about 75 KB for one meeting or 8 × 7 KB for several. (proven: src/agent.ts:110; src/main.ts:578-582)
- The `OUTPUT_LANGUAGE=toString` quirk appears in chat and notes. (proven: fixture agent_requests.json#"OUTPUT_LANGUAGE=toString")
