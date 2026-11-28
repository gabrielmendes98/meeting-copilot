# Baseline: original test suite on Windows

Recorded 2026-11-28, branch `rust-app` at HEAD `3863296` (`src/`, `tests/`, `native/` and the package files are identical to `f83c641`), Windows 10 Pro 10.0.19045, Node v24.11.1.

## Commands

```
npm ci --ignore-scripts     # exit 0 (npm retried a few tarballs it reported as corrupted, then succeeded)
npx tsc                     # exit 0, writes dist/ (TypeScript 7 from devDependencies)
node --test tests/*.test.cjs
```

`npm test` runs the same two steps (`tsc && node --test tests/*.test.cjs`). The `copy:static` and `build:native` scripts use `mkdir -p`, `cp`, `swiftc` and macOS frameworks. They were not run, and the tests don't need them.

## Result: 67 tests, 64 pass, 3 fail

| File | Tests | Result |
| --- | --- | --- |
| `tests/application-lifecycle.test.cjs` | 1 | **1 fail** (macOS key mapping) |
| `tests/application.test.cjs` | 3 | pass |
| `tests/context-ui.test.cjs` | 1 | pass |
| `tests/context.test.cjs` | 8 | pass |
| `tests/full-screenshot.test.cjs` | 3 | pass |
| `tests/history-ui.test.cjs` | 2 | pass |
| `tests/meeting-history.test.cjs` | 4 | 3 pass, **1 fail** (POSIX file mode) |
| `tests/model-selection-ui.test.cjs` | 1 | pass |
| `tests/modes-ui.test.cjs` | 1 | pass |
| `tests/overlay-layout.test.cjs` | 1 | pass |
| `tests/overlay-markdown.test.cjs` | 3 | pass |
| `tests/package-mac.test.cjs` | 3 | pass |
| `tests/permissions-ui.test.cjs` | 1 | pass |
| `tests/permissions.test.cjs` | 4 | 3 pass, **1 fail** (POSIX file mode) |
| `tests/providers.test.cjs` | 12 | pass |
| `tests/transcript-ui.test.cjs` | 5 | pass |
| `tests/transcription.test.cjs` | 14 | pass |

## The three failures

1. **`application-lifecycle.test.cjs:9` "Dock lifecycle and settings IPC enforce trusted senders and roll back shortcut conflicts"**, at line 159: `assert.equal(consumed, true)` gets `false`.
   - Cause: the test sends a workspace key event `{ code: 'Backslash', meta: true }` and expects it to trigger the `CommandOrControl+\` binding. `src/main.ts:353-354` builds `cmd+\` from `meta`. `normalizeShortcut` maps `CommandOrControl` to `cmd` only when `process.platform === "darwin"` (`src/settings-config.ts:43`), so on win32 the binding is `ctrl+\` and nothing matches.
   - Check: running the file with a preload that redefines `process.platform` as `darwin` (`node --require <preload> tests/application-lifecycle.test.cjs`) makes the whole test pass on this machine. So it is a macOS-only expectation, not a Windows bug.
   - Not run on win32: lines 160-399 of this test, which cover overlay toggle, screen context, chat, screenshots, session start, pause and end, and notes. They did run, and pass, under the forced-darwin run.
2. **`meeting-history.test.cjs:15` "history survives restart, searches across editable notes …"**, at line 27: `fs.statSync(file).mode & 0o777` is `438` (`0o666`), expected `384` (`0o600`).
   - Cause: `writePrivateJson` passes `mode: 0o600` (`src/meeting-history.ts:27`), but Windows ignores POSIX permission bits, and Node reports `0o666` for any writable file.
   - Not run on win32: lines 28-end (the malformed-file and recovery assertions). `rust/parity/fixtures/history.json` covers the same behaviour (case `list("")` with a malformed file present).
3. **`permissions.test.cjs:25` "setup cannot complete until every required OS permission is granted; completion persists with private storage"**, at line 41: the same `0o666` vs `0o600` mode assertion on the permission-completion file.
   - Not run on win32: lines 42-end (reopen, denied-screen re-lock).

## Notes for the port

- The suite needs no network, no Electron binary and no native helpers: every test stubs `electron` through `Module._load` or `vm` sandboxes.
- Private-file permissions (`0o600`/`0o700`) have no effect on Windows. The Rust port should state its Windows equivalent (default per-user ACL under `%APPDATA%`, or an explicit DACL) in `docs/PARITY.md` rather than assert mode bits.
- Some tests expect macOS key semantics (`meta` = Command). A Windows port has to choose which physical modifier `CommandOrControl` means in the workspace `before-input-event` path; the original maps it to `ctrl` on win32.
