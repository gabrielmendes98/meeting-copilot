# Meeting Copilot: the landing page

The public page that says what Meeting Copilot does and sends a visitor to get it. It presents the Windows app in [`../rust`](../rust/README.md) and the macOS app in [`../src`](../README.md). The pictures on the page are of the Windows app, and the page says so.

The page itself is specified in [docs/landing.md](docs/landing.md). This file holds the rules every page of the site follows.

## Run and build

Requirements: Node 20 or newer. The site is its own npm package; the repository root pins yarn for the Electron app, and the two don't share dependencies.

```sh
cd site
npm install
npm run dev        # http://localhost:5180
npm run build      # writes dist/
npm run preview    # serves dist/ on http://localhost:5181
```

Other scripts: `npm run typecheck`, `npm run format:check`, `npm run check-facts`.

The build needs no env file. `.env.example` lists the one optional setting.

## How it is built

- Pages are written as React components and **rendered to HTML at build time**. The built page is complete with JavaScript switched off.
- **No React runtime ships.** `scripts/prerender.mjs` fails the build if the JavaScript in `dist/` (files and inline scripts together) exceeds **15 kB gzipped**.
- The build runs in this order: `overlay-css` → `check-facts` → `vite build` → `vite build --ssr` → `prerender` → `tsc --noEmit`.
- In dev, a plugin in `vite.config.ts` fills the same two markers of `index.html` that `prerender.mjs` fills after a build.
- The build must not depend on the machine that runs it: no locale-default or time-zone-default formatting, and no "current year".

## Conventions

### No outside requests

The site makes no API calls and no request to any other host: no analytics, no cookies, no `localStorage`, no third-party scripts. Fonts come from npm packages and are served by the site itself. A change to this needs this section updated first.

### Strings

Every user-facing string, the page title and description included, goes through `t('site.…')` from `src/lib/i18n.ts`. A key the catalog does not have fails the build (`scripts/prerender.mjs`), because it would show as itself.

### The overlay on the page

The overlay shown on the page is drawn with the product's own stylesheet, not a copy of it.

- `scripts/overlay-css.mjs` reads `../src/overlay/overlay.css` and writes `src/generated/overlay.css`, with every rule scoped under `.mc-overlay`. It drops the page-level rules (`html, body`), turns `:root` into the wrapper, and turns element ids into classes, because the page shows the overlay several times. The generated file is not committed.
- `src/components/OverlayDemo.tsx` uses the structure and class names of `../src/overlay/index.html`, with the key labels and status names the Windows app shows.
- Answers are rendered by `../src/overlay/markdown.js`, at build time.
- The overlay is a picture of the interface: its buttons and input are `inert`, so they are not tab stops. The answer text stays readable by screen readers, and every example is labelled as an example.
- It leaves out the Stealth key and the Protect button (see Copy).
- On narrow screens it keeps its status, answer and composer and drops the key row and toolbar. The real overlay is 840 px wide and would be unreadable scaled down.

### Facts come from the Rust source

`scripts/check-facts.mjs` runs at the start of every build. It fails when:

- a shortcut in `src/content/shortcuts.json` differs from `SETTING_DEFAULTS` in `../rust/crates/core/src/settings.rs`;
- `src/content/modes.json` differs from `BUILT_IN_MODES` in `../rust/crates/core/src/modes.rs`, in name, group or order;
- the app lost a button or an audio source that a sentence of the page relies on (Copy Markdown; the PC, the microphone, both);
- the commands in `src/content/build.json` are not the "Build and run" block of `../rust/README.md` (Windows) and the end of the Setup block of `../README.md` (macOS);
- the Mac app in `../src` has other default shortcuts or modes, or lacks something a sentence about both systems relies on;
- the card, provider, label or placeholder in `src/content/key-field.json` is not that of the agent key field in `../rust/crates/app/src/ui/workspace.rs`.

### Identity

The page uses the app's own colours (`../rust/crates/app/src/theme.rs`), so someone who gets the app lands in something that looks like the page.

- Tokens live in `src/index.css`: `graphite`, `stage`, `panel`, `rule`, `ink`, `muted`, `signal`, `night`, `sand`.
- Status colours (recording red, reply blue, listening amber) appear only inside the overlay, where the app uses them. Whoever speaks in the drawn call is marked in `sand`, a warm neutral.
- Type: Bricolage Grotesque for headlines, the system interface font for text (Segoe UI on Windows, as in the app), JetBrains Mono for keys and times.
- No photographs, and no other product's interface or logo.

### Copy

A claim on the site must be true of the app as it is today.

- **May claim:**
    - It runs on Windows 10 and 11 and on macOS 13 or later, and nowhere else. There is no Linux app and no iOS app in this repository.
    - It listens to what the computer plays, the microphone, or both, and shows a live transcript.
    - Questions about the conversation or the screen (a region or the whole screen), answered in an overlay that stays on top.
    - The built-in modes plus your own, with your documents (PDF, Word, PowerPoint, text).
    - Meetings saved to History on the computer with AI notes, search, and Markdown export.
    - No account. Your own API key, kept in Windows Credential Manager, or encrypted on a Mac.
- **May not claim:**
    - That it is undetectable or invisible on a shared screen. The app's own text says that protection is best effort.
    - "Nothing leaves your PC." Audio, questions and screenshots go to the AI provider the user chooses, and the page says so.
    - Zoom, Meet or Teams by name. The app has not been run on a real call. The page says "any call app".
    - On-device transcription. The Cursor provider is named once, in What goes where, because on a Mac it can be sent things.
    - Linux, iOS or any system without an app in this repository.
    - "Free" or "open source" (the repository has no license), prices, speed or accuracy figures, model names, customer names or testimonials.
- **Not shown:** stealth mode, screen-share protection and auto-answer. They exist in the app, but they don't fit a page about meetings, and the first two can't be promised. Interview modes appear by name in the list of modes.
- **Examples are fictional.** The example meeting is the product sync the mock server uses (`../rust/crates/mock/src/script.rs`). Every example is labelled as one.

### Links

`src/lib/links.ts` holds every destination. A link without a destination is not rendered, so the page has no dead links.

| Link           | Destination                                                                                                                                                                                                                      |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Main button    | Today: the first set-up step, labelled "Get the app", which links to the build steps of each system. With `VITE_DOWNLOAD_URL` set, the release file, labelled "Download for Windows". The label always says what the click does. |
| GitHub         | The repository.                                                                                                                                                                                                                  |
| Privacy, Terms | Not rendered until the pages exist.                                                                                                                                                                                              |

## Screenshots of the app

The stills in `public/shots/` come from the screenshot mode of the app. Retake them by hand when a page of the app changes; the build never runs this, because it opens a window on the desktop for about two seconds.

```powershell
cd rust
cargo build -p meeting-copilot
target\debug\meeting-copilot.exe --shot S08 --out history-full.png
target\debug\meeting-copilot.exe --shot S10 --out modes-full.png
target\debug\meeting-copilot.exe --shot S07 --out transcript-full.png
```

Save each 1120×780 still as it is, and a crop of it to one whole component of the app, under `public/shots/`:

| File                    | From | Crop (left, top, right, bottom) | What it is                            |
| ----------------------- | ---- | ------------------------------- | ------------------------------------- |
| `window-transcript.png` | S07  | none                            | the window, on the Transcript page    |
| `window-history.png`    | S08  | none                            | the window, on the History page       |
| `window-modes.png`      | S10  | none                            | the window, on the Modes page         |
| `transcript.png`        | S07  | 258, 188, 1086, 386             | the Live transcript card              |
| `history.png`           | S08  | 258, 90, 1086, 508              | the History card                      |
| `modes.png`             | S10  | 258, 186, 1086, 694             | the list of modes and the mode editor |

From 1280 px the tour shows the window at its real size, running off the foot of its card. Below that each page is shown by one whole component, which scales with the screen but never below three quarters; on a phone it is cut there and fades.

## Before launch

- [ ] A release build people can download, and `VITE_DOWNLOAD_URL` set to it.
- [ ] A license for the repository.
- [ ] The repository owner's agreement to publish the page.
- [ ] Hosting and a domain. `dist/` works on any static host.
- [ ] One run of the app against a real AI provider.
- [ ] One real call, so the page can say which call apps it was tried with.
- [ ] A privacy text, and its link in the footer.
- [ ] A social preview image.
