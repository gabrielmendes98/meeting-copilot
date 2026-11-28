# OpenAI provider spec (agent adapter, config, service)
Sources: `src/providers/{openai,config,index,service,types,cursor}.ts`. Fixtures: `rust/parity/fixtures/openai_adapter.json` (35 cases, openai SDK 6.49.0), `agent_config.json` (45 cases).
Recorded 2026-11-28 from branch rust-app.

Tags: `proven` = code read or recorded fixture case (`fixture <file>#"<name>"`); `inferred`; `unknown`. Nested bullets and numbered steps inherit the tag of the line that introduces them.

## 1. Configuration

- `readAgentConfig(env)`:
  - `provider = AGENT_PROVIDER.trim().toLowerCase() || "openai"`; `model = AGENT_MODEL.trim()`; `apiKey = AGENT_API_KEY.trim() || ""`.
  - `cursor` gives model `composer-2.5` by default; `openai` gives `gpt-4.1-mini`. Each returns `{provider, apiKey, model}` in that key order.
  (proven: src/providers/config.ts:7-24; fixture agent_config.json#"readAgentConfig: cursor default model")
- Any other provider throws ``Unknown AGENT_PROVIDER "<lower-cased>". Choose openai or cursor.``. (proven: src/providers/config.ts:25; fixture agent_config.json#"readAgentConfig: unknown provider")
- `missingAgentKeys` is `[]` when the key is set, else `["AGENT_API_KEY"]`; it throws for an unknown provider. Legacy `OPENAI_API_KEY`/`CURSOR_API_KEY` are ignored. (proven: src/providers/config.ts:28-32; fixture agent_config.json#"missingAgentKeys: legacy keys ignored")
- `missingKeys()` is the de-duplicated union of the agent and transcription lists, in that order, read from `process.env`. (proven: src/env.ts:21-23; fixture agent_config.json#"missingKeys (env.ts, process.env): stt groq without either key")
- `createAgentProvider` throws `AGENT_API_KEY is not set. See .env.example.` before loading any adapter; otherwise it creates an `OpenAIProvider` or `CursorProvider`. (proven: src/providers/index.ts:9-20; fixture agent_config.json#"createAgentProvider: whitespace key")
- The base URL is hard-coded to `https://api.openai.com/v1` with `timeout: 60_000` and `maxRetries: 1`. The original has no base-URL override; `COPILOT_OPENAI_BASE_URL` is an addition of the port. (proven: src/providers/openai.ts:20-25; inferred: rust/docs/ARCHITECTURE.md config row — port addition)

## 2. Request (`POST {base}/chat/completions`)

- Headers: `authorization: Bearer <key>`, `content-type: application/json`, `accept: application/json`, `x-stainless-retry-count: 0` (then `1` on the retry), plus SDK `x-stainless-*` and user-agent headers that were not recorded. (proven: fixture openai_adapter.json#"HTTP 500 then success")
- Body key order is `model`, `reasoning_effort` (only for listed models), `messages`, `stream: true`. There is no temperature, tools or max_tokens. (proven: src/providers/openai.ts:44-52; fixture openai_adapter.json#"reasoning_effort for gpt-6.2-sol")
- `messages`: `[{role:"system", content: instructions}, {role:"user", content: parts}]`. `parts` holds `{type:"text", text}` first, only if `text` is truthy, then one `{type:"image_url", image_url:{url:"data:<mime>;base64,<data>"}}` per image. With neither, `content` is `[]`. (proven: src/providers/openai.ts:39-43,47-50; fixture openai_adapter.json#"instructions only sends empty user content", #"empty text string is omitted")
- `reasoning_effort` table (exact, case-sensitive model id):

| Model | Effort |
|---|---|
| `gpt-6.2-sol`, `gpt-6.1-terra`, `gpt-6-luna` | `low` |
| `gpt-6.2-astra` | `medium` |
| `gpt-5.4-mini` | `none` |
| anything else (`gpt-4.1-mini`, `custom-model`, `GPT-5.4-MINI`) | omitted |

(proven: src/providers/openai.ts:7-13,46; fixture openai_adapter.json#"reasoning_effort for GPT-5.4-MINI")

## 3. Streaming loop

For each SSE chunk, `choice = chunk.choices[0]`; a chunk without choices (usage) is skipped. Checks run in this order per chunk: (proven: src/providers/openai.ts:54-67)
1. If `delta.refusal` is truthy, throw `The agent declined this request.`
2. If `delta.content` is truthy, append it and call `onText(full)` with the accumulated **untrimmed** text. Empty content (`""`, the role chunk) does not fire `onText`.
3. If `finish_reason === "content_filter"`, throw `The agent response was blocked by the provider's content filter.`
4. If `finish_reason === "length"`, throw `The agent response reached the provider's output limit. Try a shorter request.`

- Content in the same chunk as `length` or `content_filter` is emitted through `onText` before the throw. (proven: fixture openai_adapter.json#"length with partial content", #"content filter after content")
- `stop` does not end the loop. Content arriving after `stop` is still appended. (proven: fixture openai_adapter.json#"content after stop is still appended")
- After the stream, if `full.trim()` is empty, throw `The agent returned an empty response. Check that the model supports this request.`; otherwise return `full.trim()`. Whitespace deltas still fire `onText` first. (proven: src/providers/openai.ts:68-69; fixture openai_adapter.json#"whitespace-only content")
- `onText` receives the accumulated text, never deltas. (proven: fixture openai_adapter.json#"normal stream")

## 4. Errors from the SDK (messages `engineDependent`, openai 6.49.0)

| Situation | Message | HTTP calls | Evidence |
|---|---|---|---|
| 401 JSON `{error:{message}}` | `401 Incorrect API key provided.` (status + message) | 1 | (proven: fixture openai_adapter.json#"HTTP 401 JSON error") |
| 401 plain text | `401 invalid key` | 1 | (proven: fixture openai_adapter.json#"HTTP 401 plain text") |
| 400 / 404 | `400 <message>` / `404 <message>`, not retried | 1 | (proven: fixture openai_adapter.json#"HTTP 404 model not found") |
| 500 twice | `500 Server error again` (the last response) | 2 | (proven: fixture openai_adapter.json#"HTTP 500 twice (one retry, then fail)") |
| 500 or 429, then 200 | success | 2 | (proven: fixture openai_adapter.json#"HTTP 429 then success") |
| fetch throws twice | `Connection error.` (`APIConnectionError`) | 2 | (proven: fixture openai_adapter.json#"network error twice") |
| SSE `data: {"error":{…}}` | the error's `message` (`Stream broke`), after earlier content was emitted | 1 | (proven: fixture openai_adapter.json#"error event inside the stream") |
| malformed SSE JSON | V8 `SyntaxError` text; the SDK also logs `Could not parse message into JSON:` to the console | 1 | (proven: fixture openai_adapter.json#"malformed SSE data") |

- The UI shows `error.message` verbatim, so a Rust port must format HTTP errors as `<status> <provider message>` and network errors as `Connection error.` to match. (inferred: rust/docs/ARCHITECTURE.md "Errors cross crate boundaries" — UI shows message)
- Retry policy: the SDK retries once (`maxRetries: 1`) on connection errors, 408, 409, 429 and 5xx, after a delay of about 0.5 s with jitter, or the server's `retry-after` / `retry-after-ms`. (inferred: node_modules/openai/client.js:560-578,605-618 — SDK internals, not app code)

## 5. Cancellation and lifecycle

- `answer` throws at once if `request.signal` is already aborted. The request runs under its own `AbortController`, linked to the caller's signal, and is tracked in `active`. `dispose()` aborts every active request, and `finally` always aborts and unlinks. (proven: src/providers/openai.ts:33-38,70-80; tests/providers.test.cjs:148-164)
- `AgentService` behaviour: (proven: src/providers/service.ts:14-50; tests/providers.test.cjs)
  - It creates the provider lazily, once, and shares the promise.
  - When `warm()` fails, it disposes the provider and clears it so the next call retries.
  - `answer` checks the signal before and after obtaining the provider.
  - After `dispose()`, calls reject with `The agent service has been disposed.`
  - `dispose()` during initialization disposes the eventual provider.

## 6. Cursor provider (not recorded; needs `@cursor/sdk`)

- `warm` creates an SDK agent with `model.id` and `params: [{id:"fast", value:"true"}]` for `composer-2.5` only. Its working directory is the packaged `agent-home`, else `./agent-home`, else `<userData>/agent-home` (mode 0700). (proven: src/providers/cursor.ts:8-16,40-51)
- `answer` sends `instructions\n\ntext` (or the instructions alone) plus the images. It merges streamed assistant text: a cumulative piece replaces the text, otherwise the piece is appended. It throws `The Cursor agent finished with an error.` when the run status is `error`, prefers the final result if it is longer, and returns it trimmed. It disposes the agent after **every** answer. (proven: src/providers/cursor.ts:27-33,53-86)
- The port targets OpenAI only (ARCHITECTURE.md lists no Cursor module). The Cursor path is therefore a deliberate omission to record in PARITY.md. (inferred: rust/docs/ARCHITECTURE.md copilot-ai table)
