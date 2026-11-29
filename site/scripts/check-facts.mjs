/*
 * Fails the build when the page says something the app does not.
 * See README.md › Facts come from the Rust source.
 *
 * - src/content/shortcuts.json must match SETTING_DEFAULTS in
 *   ../rust/crates/core/src/settings.rs for every shortcut it lists.
 * - src/content/modes.json must match BUILT_IN_MODES in
 *   ../rust/crates/core/src/modes.rs: same names, groups and order.
 * - the button and the audio sources some sentences rely on must be in the app.
 * - the commands in src/content/build.json must be the ones in the "Build and
 *   run" block of ../rust/README.md, in order.
 * - the card, provider, label and placeholder in src/content/key-field.json must be those of
 *   the agent key field in ../rust/crates/app/src/ui/workspace.rs.
 */
import { readFile } from "node:fs/promises";
import path from "node:path";

const site = path.resolve(import.meta.dirname, "..");
const rust = path.resolve(site, "../rust/crates/core/src");

const read = (file) => readFile(file, "utf8");
const json = async (file) => JSON.parse(await read(path.join(site, "src/content", file)));

/** The text of a Rust string literal's body, with its escapes resolved. */
function unescape(body) {
    return body.replace(/\\(.)/g, (_, char) => (char === "n" ? "\n" : char));
}

/** The body of `pub const NAME: … = &[ … ];`. */
function constBody(source, name, file) {
    const start = source.indexOf(`pub const ${name}:`);
    const end = start < 0 ? -1 : source.indexOf("\n];", start);
    if (start < 0 || end < 0) throw new Error(`${file}: cannot find ${name}.`);
    return source.slice(start, end);
}

const problems = [];

// ---------------------------------------------------------------- shortcuts
const settingsBody = constBody(
    await read(path.join(rust, "settings.rs")),
    "SETTING_DEFAULTS",
    "settings.rs",
);
const defaults = new Map();
for (const [, key, value] of settingsBody.matchAll(
    /\(\s*"([A-Z_]+)",\s*"((?:[^"\\]|\\.)*)"\s*\)/g,
)) {
    defaults.set(key, unescape(value));
}
const shortcuts = await json("shortcuts.json");
for (const [key, value] of Object.entries(shortcuts)) {
    if (!defaults.has(key)) problems.push(`shortcuts.json: ${key} is not a setting of the app.`);
    else if (defaults.get(key) !== value) {
        problems.push(
            `shortcuts.json: ${key} is "${value}", but the app's default is "${defaults.get(key)}".`,
        );
    }
}

// -------------------------------------------------------------------- modes
const modesBody = constBody(await read(path.join(rust, "modes.rs")), "BUILT_IN_MODES", "modes.rs");
const builtIn = [];
for (const [, block] of modesBody.matchAll(/BuiltInMode\s*\{([\s\S]*?)\n    \},/g)) {
    const title = /title:\s*"((?:[^"\\]|\\.)*)"/.exec(block);
    const group = /group:\s*(?:Some\("((?:[^"\\]|\\.)*)"\)|None)/.exec(block);
    if (!title || !group) throw new Error("modes.rs: a built-in mode has no title or group.");
    builtIn.push({
        title: unescape(title[1]),
        group: group[1] === undefined ? null : unescape(group[1]),
    });
}
if (builtIn.length === 0) throw new Error("modes.rs: found no built-in modes.");
const modes = await json("modes.json");
const show = (list) =>
    list.map((mode) => `${mode.title}${mode.group ? ` (${mode.group})` : ""}`).join(", ");
if (show(modes) !== show(builtIn)) {
    problems.push(
        `modes.json differs from the app's built-in modes.\n    page: ${show(modes)}\n    app:  ${show(builtIn)}`,
    );
}

// ------------------------------------------------ what the sentences rely on
// "Copy one as Markdown" and "what your PC plays, your microphone, or both"
// (src/lib/i18n.ts) need these in the app.
const pages = await read(path.resolve(site, "../rust/crates/app/src/ui/pages.rs"));
const settings = await read(path.resolve(site, "../rust/crates/app/src/ui/workspace.rs"));
const relied = [
    ["a Copy Markdown button", /kit::\w*button\(\s*"[^"]*",\s*"Copy Markdown"/.test(pages)],
    ["the audio source of the PC", settings.includes('Opt::new("system",')],
    ["the audio source of the microphone", settings.includes('Opt::new("microphone",')],
    ["the audio source of both", settings.includes('Opt::new("both",')],
];
for (const [what, found] of relied) {
    if (!found)
        problems.push(`i18n.ts: a sentence relies on ${what}, which the app does not have.`);
}

// ---------------------------------------------------------- build commands
const readme = (await read(path.resolve(site, "../rust/README.md"))).replace(/\r\n/g, "\n");
const build = await json("build.json");
if (!readme.includes("```powershell\n" + build.join("\n") + "\n```")) {
    problems.push(
        `build.json: rust/README.md has no command block that reads "${build.join(" ; ")}".`,
    );
}

// --------------------------------------------------------------- key field
const workspace = await read(path.resolve(site, "../rust/crates/app/src/ui/workspace.rs"));
const keyField = await json("key-field.json");
if (!workspace.includes(`kit::field("${keyField.label}", fields::input_el(&f.agent_key))`)) {
    problems.push(
        `key-field.json: the agent key field of the app is not labelled "${keyField.label}".`,
    );
}
if (!workspace.includes(`kit::settings_heading("${keyField.card}", Some(`)) {
    problems.push(`key-field.json: no card of the app's Settings is called "${keyField.card}".`);
}
if (
    !workspace.includes(
        `kit::field("${keyField.provider.label}", fields::select_el(&f.provider))`,
    ) ||
    !workspace.includes(
        `provider: fields::new_select(vec![Opt::new("openai", "${keyField.provider.value}")`,
    )
) {
    problems.push(
        `key-field.json: the app has no "${keyField.provider.label}" that offers "${keyField.provider.value}".`,
    );
}
if (!workspace.includes(`agent_key: fields::new_input("", "${keyField.placeholder}"`)) {
    problems.push(
        `key-field.json: the agent key field of the app does not say "${keyField.placeholder}".`,
    );
}

if (problems.length > 0) {
    console.error(`check-facts: the page disagrees with the app.\n  ${problems.join("\n  ")}`);
    process.exit(1);
}
console.log(
    `check-facts: ${Object.keys(shortcuts).length} shortcuts, ${modes.length} modes, ${relied.length} things the sentences rely on, ${build.length} build commands and the key field match the app`,
);
