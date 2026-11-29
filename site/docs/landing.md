# The landing page

**Route:** `/`. **Rules it follows:** [../README.md](../README.md).

## Purpose

- **Who it is for:** someone who sits in calls on a Windows PC or a Mac and wants answers and notes from them.
- **Its one job:** get that person to the app (the main button).
- **What it leads with:** meetings. Interview modes appear by name in the list of modes and nowhere else.

## Layout

One column of sections, each inside a 1200 px wide column. The page is dark, like the app.

```
┌ ▣ Meeting Copilot        What you get · One meeting · Set up · …  GitHub ┐
│ HERO                                                                     │
│  Headline in two lines                                                   │
│  One sentence                          [main button]  See one meeting ↓  │
│                             Windows and macOS · your own key · no account │
│  ┌ a drawn call window: a shared slide, the people, the captions ─────┐  │
│  │ ● ● ● ●        ┌ the overlay, at its real size ─────────────────┐  │  │
│  └────────────────│  the answer streams in                         │──┘  │
│   Ctrl + Enter ──▶└────────────────────────────────────────────────┘     │
├ WHAT YOU GET                                                             │
│  The overlay: move, dim, hide it     │  a page of notes with it on top   │
│  Every meeting │ A live transcript │ A mode for each kind of meeting     │
│  the window of the app, on the page of the chosen one                    │
├ ONE MEETING, START TO FINISH  (stays on screen while the page scrolls)   │
│  ●────────●──────────────●──────────────────────────────●  the clock     │
│  07:42, the keys, what happens       │  the call, and the overlay over it │
│  (or, without motion, four columns under the ruler)                      │
├ SET UP IN THREE STEPS                                                    │
├ WHAT GOES WHERE: your computer  ⇄  the provider you choose               │
├ CLOSING BAND: headline + [main button]      │  the keys, large           │
└ FOOTER: the name · on this page · get it · what it needs · small print   ┘
```

## Sections

### Header

- The app icon and name, linking to the top of the page.
- Links to the four sections (from 1024 px) and the GitHub link, which is brighter because it leaves the page. No button: the hero has it.
- A "Skip to content" link is the first tab stop.

### Hero

- **Top block:** the `h1` across the top, in two lines; under it, from 1024 px in two columns, one sentence of body text on the left and, flush with the right edge, the main button, a link to the meeting section and a line of three facts (Windows and macOS, your own API key, no account). Below 1024 px everything stacks.
- **The stage** comes straight under it, so the first screen shows the product. Top to bottom it reads: what is shared, what is asked, what the app answers.
    - **A call, drawn in CSS as a window** on the page itself: a title bar with its buttons; a slide someone is sharing, with four people beside it (under it on a phone), each with a quiet tint of their own and the speaker edged in the sand their name has in the captions; from 1024 px the form the slide is about, as a small screen on the slide; a captions line with the question someone just asked; and the call controls. The same drawing at every width. No photographs and no other product's interface.
    - **The overlay at its real size, as a window of its own,** with a shadow. From 1280 px it lies over the lower right of the call and hangs off it, under the row of the captions and the controls, so it covers none of them. Below that it stands under the call.
- **The overlay** is in the "answer" state with an example answer to the question in the captions line; the answer comes from what was said earlier in the call, not from the slide on screen, because that is what the app adds. The call, the slide and the answer are the meeting the mock server plays (`rust/crates/mock/src/script.rs`). The full answer is in the HTML.
- **The keys:** from 1280 px the two key caps of the Ask shortcut stand beside the overlay, with "You press, it answers" under them and a line from them to the answer. Below that they are a small bar on the lower edge of the call, above the overlay they bring up. It is how the question was put.
- **The whole picture fits the first screen** where the screen is at least about 900 px tall: the slide takes the height that is left.
- **In order, once, after the page loads** (under three seconds): the headline, text and button are there from the first frame; then the call, the question in its captions, the overlay (its Recording pill, listening), the key caps going down (and the same key lighting in the overlay's own key row), the line running from them, and the answer word by word. With reduced motion, or with animation unavailable, everything is simply there.
- **Phone:** the overlay keeps its status, answer and composer. Narrower than 900 px it drops its key row, which would wrap.

### What you get

Four things, each shown by the thing itself. The overlay comes first, in a panel of its own. The other three are a tour of the app.

| Item                                                                  | Shown by                                                                                                                                                                                                         |
| --------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The overlay stays on top of any app; keys move it, dim it and hide it | One overlay over a drawn page of notes. Beside it, each of the three things has the keys that do it in the app and a choice the reader can make on the page: Left, Middle, Right; 100%, 60%, 30%; Shown, Hidden. |
| Meetings saved locally, with notes, search and Markdown export        | The History page of the app.                                                                                                                                                                                     |
| A live transcript of the call                                         | The Transcript page of the app.                                                                                                                                                                                  |
| The built-in modes, your own modes, and your documents                | The Modes page of the app. The count comes from `modes.json`.                                                                                                                                                    |

- **The page of notes is words, not bars:** it and the overlay's answer are from the mock's meeting (launch on March 14, iOS blocked, look again on Monday), with a small chart. The overlay starts clear of every word at every width (the gate checks it). From 1280 px its last row ends beside the overlay, so Left and Middle move it over that row and dimming shows what it does.
- **The choices beside the overlay are radio buttons, not a script.** The stylesheet moves, dims or hides the overlay from which one is checked (`:has()`), so the page still ships no JavaScript. They are keyboard reachable, each group is one tab stop, and the change is instant with reduced motion. In a browser without `:has()` they do nothing and the overlay stays as drawn. Under 1024 px the overlay comes before the choices, so both are in view.
- **The tour, from 1280 px:** three tabs, each a title and its sentence, over the window of the app at its real size. Choosing a tab turns the window to that page. The window runs off the foot of the card. The chosen tab has the accent along its top and runs into the window's ground. Choosing is a radio button again (one tab stop, arrow keys move, the whole tab is the target), with a plain sibling selector, so it works without `:has()`. History is chosen when the page loads. Nothing but the window changes, so nothing is hidden from a reader who never chooses.
- **Below 1280 px there is no tour:** each of the three has its sentence and a still of one whole component of that page under it.
- **Nothing is shrunk below its real size** where the page has room. Below 1280 px a still scales with the screen, never below three quarters; on a phone it is cut there and fades.

### One meeting, start to finish

The page's signature. The overlay shows a session clock; this section tells one example meeting along it.

- **The clock line** is a ruler of 42 minutes. Its four marks sit where their times fall, so the gaps are true.
- **Each stop** shows its time, the keys that cause it (from `shortcuts.json`), one or two sentences, and the overlay in that state. In the static layout it also shows, small, what the stop draws on or leaves behind (`MeetingStopArt`): a line of the call, the chart in its box, the row in History. In the scroll-driven layout the scene shows the same things large.
- **Two layouts over the same markup.**
    - **Static:** four columns under the ruler, with a line from each mark to its column. This is the whole section, complete, on phones and tablets, on short screens, with reduced motion, and in browsers without scroll-driven animation.
    - **Scroll-driven** (at least 1024 px wide and 760 px tall, motion allowed, `animation-timeline` supported): the section is a little over three screens tall and its frame stays on screen while the page scrolls through it. One large clock runs on the left as the page scrolls and holds at each stop (during the first it runs on a little, while two people talk); a playhead runs along the ruler with it and the marks fill as it passes. The words of a stop leave before the clock runs on and the next arrive as it stops, so no time stands over another stop's words. One stop at a time is shown: its words under the clock, and on the right a drawn call with the overlay lying over its lower edge.
- **The scene** behind the overlay is scenery, hidden from screen readers: the call's tiles, its captions (two lines during the first stop, the second of which is the one the 07:42 answer quotes, then the question), the tile of whoever speaks lit, a shared slide with the chart the answer reads, the box dragged around everything that answer reads, and at the end the app's History card (the same still as in What you get) with the meeting at the top of its list marked. Between two answers the overlay is there, listening, as it is in the app, someone speaks while the clock runs, and a line under the clock says that the session goes on. On a short screen the slide drops its weeks and then its title, so that it fits its window (the gate checks 1440 by 900, 1280 by 800 and 1024 by 768). Everything the section says is in the stops.
- **Order within a stop:** the stop arrives, the keys go down, and then the overlay answers, word by word as the page scrolls. At 19:05 the box is drawn before the answer appears. At 42:10 the keys go down, the overlay says that the recording stopped, the call steps back, History opens over it and the row of the meeting is marked.
- **No JavaScript.** The timing is CSS written by `MeetingClock.tsx` from `src/content/meeting.ts`, so the page and the data cannot drift.

| Time  | Keys                 | What happens                                                       | Overlay                    | Drawn small            |
| ----- | -------------------- | ------------------------------------------------------------------ | -------------------------- | ---------------------- |
| 00:00 | Start or end session | You start a session and it listens                                 | Recording                  | What Priya says        |
| 07:42 | Ask                  | Someone asks, and you ask about the conversation                   | Answer from the transcript | What Marcus said       |
| 19:05 | Region screenshot    | You drag a box around part of the screen                           | Answer from the screenshot | The chart in its box   |
| 42:10 | Start or end session | You end the session; the transcript is saved and notes are written | Ready                      | The meeting in History |

### Set up in three steps

A real sequence, so it is numbered: get the app, paste your API key, start a session. Each step shows the thing itself in a frame of one height, with the number of the step before its title, one or two sentences, and one last line under a rule (where the steps are, where the key is kept, the keys that ask) that is level with its neighbours:

1. a terminal window with the commands that build and start the app on each system (`build.json`, checked against `rust/README.md` and `README.md`), and a link to each system's build steps; when a download exists, the name of the file instead;
2. the AI agent card of the Settings page of the app, drawn with the app's own heading, labels, choice and placeholder (`key-field.json`, checked against `workspace.rs`);
3. the keys that start a session, as key caps, and the overlay as it looks from then on.

Three columns from 1024 px; on a tablet one step to a row, the thing beside its words; on a phone one under the other.

### What goes where

A diagram of two boxes and what crosses between them.

- **Stays on your computer:** transcripts and notes, your documents and modes, your settings, and your API key (in Windows Credential Manager, or encrypted on a Mac).
- **Goes to the AI provider you choose**, in the same box under a rule, because it starts there: short clips of the audio of the call, your question with the transcript and the documents the mode uses, a screenshot only when you ask about your screen, and the transcript when a session ends (the app writes the notes with it, `archive_session` in `controller.rs`).
- **The AI provider you choose**, a box of the same two halves across the gap, tinted with the signal colour: who it can be (OpenAI for answers, notes and the transcript; Groq for the transcript only; Cursor for answers and notes, on a Mac only), and under a rule what it sends back for each thing: the words that were said, an answer, an answer about the picture, meeting notes. Both lists stand on one row pitch. From 768 px one pair of arrows crosses the gap, out in the signal colour and back in grey. On a phone what comes back is a second line under each thing, and the provider is a box of its own at the end.
- One statement beside the heading, on the column of the provider, in the headline face: there is no Meeting Copilot account and no Meeting Copilot server.

### Closing band

On the `signal` colour, the only loud surface on the page: a headline and the main button, and across from them the keys that start and end a session, with one line under them on what they do. Nothing else.

### Footer

- The name and one line on what it is.
- **On this page:** links to the four sections. **Get it:** the main link and GitHub, plus any other link in `links.ts` that has a destination. **What it needs:** Windows or macOS, an OpenAI key, a call. The links are underlined when pointed at. From 1024 px these columns start where the keys of the band do.
- Below a rule, as one small print: transcribing a call can need the consent of the other people, and the meeting on the page is made up.

## Two systems

The page offers the Windows app and the macOS app. They share their default shortcuts, modes and History buttons (`check-facts` holds both to it). Where they differ the page says both: the build steps, where the key is kept, and Cursor, which only the Mac app can use. The key caps are the Windows ones; beside the hero's keys, the overlay's keys, the meeting and the closing band a line gives the Mac keys (Cmd for Ctrl, Option for Alt). The pictures are of the Windows app, and the small print says so.

## Behaviour

- **Widths:** checked at 375, 768, 1280 and 1440 px. No horizontal scroll at any of them.
- **Phone:** one column. The overlay drops its key row and toolbar. The clock line is hidden and the four stops stack, each with its time. Stills keep their shape and scale down.
- **Motion:** the hero's opening sequence (above), a button that gives a little when pressed, and the scroll-driven meeting section (above), which moves only as far as the reader scrolls. All are off under `prefers-reduced-motion`. Nothing runs on its own for more than a few seconds: the dot of the app's recording pill pulses in the app and holds still on the page.
- **Keyboard:** every link shows a visible focus ring. Nothing inside an overlay example is a tab stop.
- **Head:** `width=device-width`, the title and description from the catalog, the app icon as favicon. No canonical address until a domain exists.

## API calls

None.

## Out of scope

- Pricing, a privacy page and a terms page (no content exists).
- Linux and iOS: there is no app for them in this repository.
- Stealth mode, screen-share protection and auto-answer (see Copy in the README).
- Video, photographs and 3D. Generated imagery is to come later, as a step of its own.
