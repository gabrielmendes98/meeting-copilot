#!/usr/bin/env node
// Records the behaviour of the compiled TypeScript app (dist/*.js) as JSON fixtures
// for the Rust port. Run from anywhere: `node rust/parity/record.cjs` (needs `npx tsc` first).
// Output: rust/parity/fixtures/*.json, each `{ recordedOn, node, ..., cases: [...] }`.
'use strict';

const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const Module = require('node:module');
const crypto = require('node:crypto');

const ROOT = path.resolve(__dirname, '..', '..');
const DIST = path.join(ROOT, 'dist');
const OUT = path.join(__dirname, 'fixtures');
const dist = (file) => path.join(DIST, file);
if (!fs.existsSync(dist('settings-config.js'))) {
  console.error('dist/ is missing: run `npm ci --ignore-scripts && npx tsc` at the repository root first.');
  process.exit(1);
}

// ---------------------------------------------------------------- determinism and stubs
const TEMP = fs.mkdtempSync(path.join(os.tmpdir(), 'copilot-parity-'));
process.on('exit', () => fs.rmSync(TEMP, { recursive: true, force: true }));
let tempCounter = 0;
function tempDir(label) {
  const dir = path.join(TEMP, `${String(++tempCounter).padStart(3, '0')}-${label}`);
  fs.mkdirSync(dir, { recursive: true });
  return dir;
}

// Valid lowercase v4-shaped UUIDs from a counter (history ids must match /^[\da-f]{8}(-[\da-f]{4}){3}-[\da-f]{12}$/).
// Temporary-file names from writePrivateJson draw from a separate counter so entity ids stay 1, 2, 3...
let uuidCounter = 0;
let tempUuidCounter = 0;
function resetUuids() { uuidCounter = 0; }
crypto.randomUUID = () => (new Error().stack.includes('writePrivateJson')
  ? `ffffffff-ffff-4fff-bfff-${(++tempUuidCounter).toString(16).padStart(12, '0')}`
  : `00000000-0000-4000-8000-${(++uuidCounter).toString(16).padStart(12, '0')}`);

// Electron is not loaded; the main-process modules only need these members.
const fakeSafeStorage = {
  available: true,
  isEncryptionAvailable() { return this.available; },
  encryptString(value) { return Buffer.from(`enc:${value}`, 'utf8'); },
  decryptString(buffer) { return buffer.toString('utf8').replace(/^enc:/, ''); },
};
const electron = {
  userData: tempDir('userData'),
  app: { getPath: () => electron.userData, getAppPath: () => ROOT, isPackaged: false },
  safeStorage: fakeSafeStorage,
  dialog: { showOpenDialog: async () => ({ canceled: true, filePaths: [] }) },
  BrowserWindow: class {},
};
const originalLoad = Module._load;
Module._load = function (name, ...args) {
  return name === 'electron' ? electron : originalLoad.call(this, name, ...args);
};

const settingsConfig = require(dist('settings-config.js'));
const { settingDefaults, secretKeys, shortcutKeys, legacyShortcutDefaults, meetingLanguages } = settingsConfig;

// Hermetic environment: every key the app reads is removed and set per case.
const APP_KEYS = [...new Set([
  ...Object.keys(settingDefaults), ...secretKeys,
  'OPENAI_API_KEY', 'CURSOR_API_KEY', 'GROQ_API_KEY',
])];
const BASE_ENV = { ...process.env };
for (const key of APP_KEYS) delete BASE_ENV[key];
function setEnv(env = {}) {
  for (const key of Object.keys(process.env)) if (!(key in BASE_ENV)) delete process.env[key];
  for (const key of APP_KEYS) delete process.env[key];
  Object.assign(process.env, env);
}
function appEnv() {
  return Object.fromEntries(APP_KEYS.filter((key) => process.env[key] !== undefined).map((key) => [key, process.env[key]]));
}
setEnv();

const PLATFORM_DESCRIPTOR = Object.getOwnPropertyDescriptor(process, 'platform');
function withPlatform(platform, fn) {
  Object.defineProperty(process, 'platform', { ...PLATFORM_DESCRIPTOR, value: platform });
  try { return fn(); } finally { Object.defineProperty(process, 'platform', PLATFORM_DESCRIPTOR); }
}

// `{"$undefined": true}` in a fixture input stands for a JavaScript `undefined` argument/value.
const UNDEFINED = { $undefined: true };
function decode(value) {
  if (Array.isArray(value)) return value.map(decode);
  if (value && typeof value === 'object') {
    if (value.$undefined === true && Object.keys(value).length === 1) return undefined;
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, decode(v)]).filter(([, v]) => v !== undefined));
  }
  return value;
}

function errorKind(error) {
  if (!(error instanceof Error)) return { errorName: typeof error };
  if (error.name !== 'Error') return { errorName: error.name };
  if (error.constructor.name !== 'Error') return { errorName: error.constructor.name };
  return {};
}
function caseOf(name, input, fn, extra = {}) {
  try {
    const output = fn();
    return { name, ...extra, input, output: output === undefined ? null : output };
  } catch (error) {
    return { name, ...extra, input, error: error.message, ...errorKind(error) };
  }
}
async function caseOfAsync(name, input, fn, extra = {}) {
  try {
    const output = await fn();
    return { name, ...extra, input, output: output === undefined ? null : output };
  } catch (error) {
    return { name, ...extra, input, error: error.message, ...errorKind(error) };
  }
}

const OPENAI_VERSION = JSON.parse(fs.readFileSync(path.join(ROOT, 'node_modules/openai/package.json'), 'utf8')).version;
const INTL = Intl.DateTimeFormat().resolvedOptions();
const written = [];
function writeFixture(file, cases, extraStamp = {}) {
  const names = new Set();
  for (const item of cases) {
    if (names.has(item.name)) throw new Error(`Duplicate case name in ${file}: ${item.name}`);
    names.add(item.name);
  }
  fs.mkdirSync(OUT, { recursive: true });
  const body = { recordedOn: process.platform, node: process.version, ...extraStamp, cases };
  fs.writeFileSync(path.join(OUT, file), `${JSON.stringify(body, null, 2)}\n`);
  written.push([file, cases.length]);
}

// Position-distinguishable filler: "t0 t1 t2 ..." cut to exactly `length` UTF-16 units.
function filler(length, prefix = 't') {
  let text = '';
  for (let i = 0; text.length < length; i++) text += `${prefix}${i} `;
  return text.slice(0, length);
}
// Places a non-BMP character so that its two UTF-16 units sit at [index, index + 1].
function withAstralAt(text, index, char = '😀') {
  return text.slice(0, index) + char + text.slice(index + 2);
}

// ---------------------------------------------------------------- normalize_shortcut.json
function recordNormalizeShortcut() {
  const values = [
    ...new Set([
      ...shortcutKeys.map((key) => settingDefaults[key]),
      ...Object.values(legacyShortcutDefaults),
      'CmdOrCtrl+R', 'CommandOrControl+R', 'commandorcontrol+r', 'Command+R', 'Cmd+R', 'Control+R', 'Ctrl+R',
      'Option+Space', 'Alt+Space', 'Super+Space', 'Meta+X', 'Shift+Alt+Ctrl+Cmd+K', 'Control+Option+Command+Space',
      ' Alt + Shift + S ', 'alt+shift+s', 'ALT+SHIFT+S', 'Shift+Alt+S', 'Alt+Shift+Return', 'Alt+Shift+Enter',
      'Alt+Esc', 'Alt+Escape', 'Alt+Backslash', 'Ctrl+\\', 'Alt+Comma', 'Ctrl+,', 'Ctrl+Plus', 'Ctrl++', '+', '',
      'A', 'a', 'F12', 'Shift+F1', 'Ctrl+Shift+|', 'Ctrl+Alt+Delete', 'Alt+Alt+X', 'Shift+Ctrl', 'Ctrl+ArrowUp',
      'Ctrl+Up', 'commandorcontrol+return', 'Ctrl+Shift+Backspace', 'Ctrl + Shift + Up', 'Ctrl+İ', 'AltGr+E',
      'Ctrl+Space+Shift',
    ]),
  ];
  const cases = [];
  for (const platform of ['darwin', 'win32']) {
    for (const value of values) {
      cases.push(caseOf(`${platform} ${JSON.stringify(value)}`, { value, platform },
        () => settingsConfig.normalizeShortcut(value, platform)));
    }
  }
  writeFixture('normalize_shortcut.json', cases);
}

// ---------------------------------------------------------------- validate_settings.json
function recordValidateSettings() {
  const cases = [];
  const base = { ...settingDefaults };
  const add = (name, input, platform = 'win32') => {
    cases.push(caseOf(name, input, () => withPlatform(platform, () => settingsConfig.validateSettings(decode(input))), { platform }));
  };
  add('defaults', base);
  add('unknown keys are dropped', { ...base, ignored: 'untrusted', shortcutVersion: '2', OPENAI_API_KEY: 'old' });
  add('values are trimmed', { ...base, AGENT_MODEL: '  gpt-4o  ', OVERLAY_DISPLAY: ' 2 ', HOTKEY: ' Alt+9 ' });
  for (const [name, input] of [['null', null], ['string', 'settings'], ['number', 42], ['true', true], ['array', []], ['empty object', {}], ['missing', UNDEFINED]]) {
    add(`non-object input: ${name}`, input);
  }
  for (const key of Object.keys(settingDefaults)) {
    add(`missing ${key}`, { ...base, [key]: UNDEFINED });
    add(`number ${key}`, { ...base, [key]: 5 });
    add(`blank ${key}`, { ...base, [key]: '' });
    add(`whitespace ${key}`, { ...base, [key]: '   ' });
  }
  for (const key of ['AGENT_MODEL', 'HOTKEY', 'OVERLAY_DISPLAY']) {
    add(`${key} 200 chars`, { ...base, [key]: key === 'OVERLAY_DISPLAY' ? '1'.repeat(200) : 'm'.repeat(200) });
    add(`${key} 201 chars`, { ...base, [key]: 'm'.repeat(201) });
  }
  add('AGENT_MODEL 200 chars after trim', { ...base, AGENT_MODEL: ` ${'m'.repeat(200)} ` });
  add('AGENT_MODEL 100 astral chars (200 UTF-16 units)', { ...base, AGENT_MODEL: '😀'.repeat(100) });
  add('AGENT_MODEL 101 astral chars (202 UTF-16 units)', { ...base, AGENT_MODEL: '😀'.repeat(101) });
  add('AGENT_MODEL 199 chars plus one astral (201 units)', { ...base, AGENT_MODEL: `${'m'.repeat(199)}😀` });
  const enums = {
    AGENT_PROVIDER: ['openai', 'cursor', 'OpenAI', ' cursor ', 'anthropic'],
    STT_PROVIDER: ['auto', 'macos', 'openai', 'groq', 'speech', 'local', 'AUTO'],
    MEETING_AUDIO_LANGUAGE: [...Object.keys(meetingLanguages), 'en', 'en-us', 'EN-US', 'toString', 'constructor', 'hasOwnProperty', 'pt_BR'],
    OUTPUT_LANGUAGE: ['ja-JP', 'zh-CN', 'xx-XX', 'toString'],
    AUDIO_SOURCE: ['system', 'microphone', 'both', 'System', 'mic'],
    OVERLAY_DISPLAY: ['primary', 'cursor', '0', '2', '12345678901234567890', '-1', '1.5', 'Primary', '٣', '1 2', ' 3 ', '0x1', 'cursor1'],
    AUTO_LAUNCH: ['on', 'off', 'ON', 'true'],
    AUTO_ANSWER: ['on', 'off', 'ON', 'true', ' on '],
    OVERLAY_OPACITY: ['30', '100', '29', '101', '50.5', 'NaN', 'Infinity', '-Infinity', '0x32', '5e1', '50.0', '030', '+50', '1e2', '-0',
      ' 70 ', '0b110010', '0o62', '50abc', '1_0', '30.000000000000001', '99.99999999999999999', '.5e2', '50.', '3e1', '0', '-50'],
  };
  for (const [key, values] of Object.entries(enums)) {
    for (const value of values) add(`${key}=${JSON.stringify(value)}`, { ...base, [key]: value });
  }
  // Error precedence: the per-key loop runs in settingDefaults order, then the enum checks, then shortcuts, then secrets.
  add('precedence: blank opacity before bad provider', { ...base, AGENT_PROVIDER: 'bad', OVERLAY_OPACITY: '' });
  add('precedence: bad provider before bad STT', { ...base, AGENT_PROVIDER: 'bad', STT_PROVIDER: 'bad' });
  add('precedence: bad STT before bad language', { ...base, STT_PROVIDER: 'bad', OUTPUT_LANGUAGE: 'bad' });
  add('precedence: bad audio source before bad display', { ...base, AUDIO_SOURCE: 'bad', OVERLAY_DISPLAY: 'bad' });
  add('precedence: bad display before bad auto launch', { ...base, OVERLAY_DISPLAY: 'bad', AUTO_LAUNCH: 'bad' });
  add('precedence: bad auto launch before bad auto answer', { ...base, AUTO_LAUNCH: 'bad', AUTO_ANSWER: 'bad' });
  add('precedence: bad auto answer before bad opacity', { ...base, AUTO_ANSWER: 'bad', OVERLAY_OPACITY: '5' });
  add('precedence: bad auto launch before bad opacity', { ...base, AUTO_LAUNCH: 'bad', OVERLAY_OPACITY: '5' });
  add('precedence: bad opacity before shortcut conflict', { ...base, OVERLAY_OPACITY: '5', HOTKEY: settingDefaults.SETTINGS_HOTKEY });
  add('precedence: shortcut conflict before invalid secret', { ...base, HOTKEY: settingDefaults.SETTINGS_HOTKEY, AGENT_API_KEY: 5 });
  add('precedence: too long before missing later key', { ...base, AGENT_PROVIDER: 'x'.repeat(201), HOTKEY: UNDEFINED });
  // Secrets.
  add('secret AGENT_API_KEY trimmed', { ...base, AGENT_API_KEY: '  sk-test  ' });
  add('secret STT_PROVIDER_API_KEY kept', { ...base, STT_PROVIDER_API_KEY: 'gsk-test' });
  add('secrets both, output order', { STT_PROVIDER_API_KEY: 'stt', AGENT_API_KEY: 'agent', ...base });
  add('secret blank dropped', { ...base, AGENT_API_KEY: '' });
  add('secret whitespace dropped', { ...base, AGENT_API_KEY: '   ', STT_PROVIDER_API_KEY: '\t' });
  add('secret null rejected', { ...base, AGENT_API_KEY: null });
  add('secret number rejected', { ...base, STT_PROVIDER_API_KEY: 5 });
  add('secret boolean rejected', { ...base, AGENT_API_KEY: true });
  add('secret object rejected', { ...base, AGENT_API_KEY: {} });
  add('secret 1000 chars has no length limit', { ...base, AGENT_API_KEY: 'k'.repeat(1000) });
  add('secret missing is fine', { ...base, AGENT_API_KEY: UNDEFINED });
  // Shortcuts, recorded on both platforms because validateSettings normalizes with process.platform (settings-config.ts:73).
  const shortcutCases = [
    ['duplicate default (FULL_SCREENSHOT = HOTKEY)', { FULL_SCREENSHOT_HOTKEY: settingDefaults.HOTKEY }],
    ['alias Shift+Option+Space = Alt+Shift+Space', { SCREEN_ASSIST_HOTKEY: 'Shift+Option+Space' }],
    ['alias Ctrl+Option+Space = Alt+Ctrl+Space', { STEALTH_HOTKEY: 'Ctrl+Option+Space' }],
    ['spacing and case " alt + shift + s " = STEALTH', { HOTKEY: ' alt + shift + s ' }],
    ['Ctrl+R vs CommandOrControl+R (win32 only)', { HOTKEY: 'Ctrl+R' }],
    ['Control+R vs CommandOrControl+R (win32 only)', { HOTKEY: 'Control+R' }],
    ['Cmd+R vs CommandOrControl+R (darwin only)', { HOTKEY: 'Cmd+R' }],
    ['Command+R vs CommandOrControl+R (darwin only)', { HOTKEY: 'Command+R' }],
    ['Ctrl+Return vs CommandOrControl+Enter (win32 only)', { CLEAR_CHAT_HOTKEY: 'Ctrl+Return' }],
    ['Ctrl+Backslash vs CommandOrControl+\\ (win32 only)', { HOTKEY: 'Ctrl+Backslash' }],
    ['Cmd+Comma vs CommandOrControl+, (darwin only)', { HOTKEY: 'Cmd+Comma' }],
    ['two blank optional shortcuts do not conflict', { HOTKEY: '', OVERLAY_TOGGLE_HOTKEY: '', CLEAR_CHAT_HOTKEY: '  ' }],
    ['all optional shortcuts blank', Object.fromEntries(shortcutKeys.filter((k) => k !== 'STEALTH_HOTKEY').map((k) => [k, '']))],
    ['blank STEALTH_HOTKEY', { STEALTH_HOTKEY: '' }],
    ['unique custom shortcuts', { HOTKEY: 'Alt+1', SCREENSHOT_HOTKEY: 'Alt+2', STEALTH_HOTKEY: 'Alt+3' }],
    ['legacy defaults are accepted as-is', Object.fromEntries(Object.entries(legacyShortcutDefaults))],
    ['swap two defaults', { HOTKEY: settingDefaults.SETTINGS_HOTKEY, SETTINGS_HOTKEY: settingDefaults.HOTKEY }],
    ['garbage shortcut text is accepted', { HOTKEY: 'not a shortcut' }],
    ['Ctrl++ vs Ctrl+Plus', { HOTKEY: 'Ctrl++', SETTINGS_HOTKEY: 'Ctrl+Plus' }],
  ];
  for (const platform of ['win32', 'darwin']) {
    for (const [name, overrides] of shortcutCases) add(`shortcuts ${platform}: ${name}`, { ...base, ...overrides }, platform);
  }
  writeFixture('validate_settings.json', cases);
}

// ---------------------------------------------------------------- settings_tables.json
function recordSettingsTables() {
  const cases = [
    { name: 'settingDefaults', input: null, output: Object.entries(settingDefaults) },
    { name: 'secretKeys', input: null, output: [...secretKeys] },
    { name: 'shortcutKeys', input: null, output: [...shortcutKeys] },
    { name: 'legacyShortcutDefaults', input: null, output: Object.entries(legacyShortcutDefaults) },
    { name: 'meetingLanguages', input: null, output: Object.entries(meetingLanguages) },
  ];
  // Which keys accept a blank value (optionalShortcuts at settings-config.ts:28 is not exported; derived by behaviour).
  const blankAllowed = Object.keys(settingDefaults).filter((key) => {
    try { settingsConfig.validateSettings({ ...settingDefaults, [key]: '' }); return true; } catch { return false; }
  });
  cases.push({ name: 'blank-allowed keys (behavioural)', input: null, output: blankAllowed });
  for (const value of [UNDEFINED, ...Object.keys(meetingLanguages), '', 'xx', ' pt-BR ', 'pt-br', 'toString', 'constructor']) {
    const env = value === UNDEFINED ? {} : { OUTPUT_LANGUAGE: value };
    cases.push(caseOf(`outputLanguage OUTPUT_LANGUAGE=${JSON.stringify(decode(value)) ?? 'unset'}`, { env }, () => {
      setEnv(env);
      const result = settingsConfig.outputLanguage();
      return typeof result === 'string' ? result : { nonString: typeof result, asText: String(result) };
    }, { fn: 'outputLanguage' }));
  }
  setEnv();
  writeFixture('settings_tables.json', cases);
}

// ---------------------------------------------------------------- settings_store.json (loadSettings / publicSettings / saveSettings)
function recordSettingsStore() {
  const settings = require(dist('settings.js'));
  const cases = [];
  const fake = (value) => Buffer.from(`enc:${value}`, 'utf8').toString('base64');
  const load = (name, stored, env = {}) => {
    const dir = tempDir('settings-load');
    electron.userData = dir;
    if (stored !== null) fs.writeFileSync(path.join(dir, 'settings.json'), typeof stored === 'string' ? stored : JSON.stringify(stored));
    cases.push(caseOf(name, { settingsJson: stored, env }, () => {
      setEnv(env);
      settings.loadSettings();
      return { env: appEnv() };
    }, { fn: 'loadSettings', ...(typeof stored === 'string' ? { engineDependent: true } : {}) }));
  };
  load('no settings file', null);
  load('stored values override env (Object.assign)', { AGENT_MODEL: 'gpt-4o', HOTKEY: 'Alt+1', shortcutVersion: '2' }, { AGENT_MODEL: 'from-env' });
  load('non-string stored values ignored', { AGENT_MODEL: 5, OVERLAY_OPACITY: 70, HOTKEY: null, shortcutVersion: '2' });
  load('unknown stored keys ignored', { SOMETHING: 'x', OPENAI_API_KEY: 'k', shortcutVersion: '2' });
  load('secrets decrypted (fake safeStorage: base64 of "enc:" + value)', { AGENT_API_KEY: fake('sk-agent'), STT_PROVIDER_API_KEY: fake('gsk-stt'), shortcutVersion: '2' });
  load('legacy shortcuts migrate without shortcutVersion', Object.fromEntries(Object.entries(legacyShortcutDefaults)));
  load('legacy migration is case-insensitive and trims', { HOTKEY: '  alt+SPACE  ', CLEAR_CHAT_HOTKEY: 'alt+shift+backspace' });
  load('legacy migration skipped with shortcutVersion "2"', { HOTKEY: 'Alt+Space', shortcutVersion: '2' });
  load('legacy migration with shortcutVersion 2 (number) still migrates', { HOTKEY: 'Alt+Space', shortcutVersion: 2 });
  load('legacy value only in env is migrated', {}, { HOTKEY: 'Alt+Space', OVERLAY_TOGGLE_HOTKEY: 'alt+shift+b' });
  load('non-legacy custom shortcut kept', { HOTKEY: 'Alt+7' });
  load('blank stored shortcut kept', { HOTKEY: '', shortcutVersion: '2' });
  load('malformed settings.json throws', '{not json');

  const pub = (name, env) => cases.push(caseOf(name, { env }, () => { setEnv(env); return settings.publicSettings(); }, { fn: 'publicSettings' }));
  pub('empty env gives defaults', {});
  pub('values trimmed; blank non-shortcut falls back', { AGENT_MODEL: '  gpt-4o ', AUDIO_SOURCE: '   ', OVERLAY_OPACITY: '' });
  pub('blank shortcut stays blank, whitespace trims to blank', { HOTKEY: '', OVERLAY_TOGGLE_HOTKEY: '   ', SCREENSHOT_HOTKEY: ' Alt+1 ' });
  pub('provider names lower-cased', { AGENT_PROVIDER: 'OpenAI', STT_PROVIDER: 'GROQ' });
  pub('cursor without model shows composer-2.5', { AGENT_PROVIDER: 'Cursor' });
  pub('cursor with whitespace model shows composer-2.5', { AGENT_PROVIDER: 'cursor', AGENT_MODEL: '  ' });
  pub('cursor with model keeps model', { AGENT_PROVIDER: 'cursor', AGENT_MODEL: 'gpt-5' });
  pub('speech and local map to macos', { STT_PROVIDER: 'Speech' });
  pub('local maps to macos', { STT_PROVIDER: 'local' });
  pub('key flags', { AGENT_API_KEY: ' sk ', STT_PROVIDER_API_KEY: '  ' });
  pub('invalid values are passed through', { AGENT_PROVIDER: 'Anthropic', OVERLAY_OPACITY: 'abc' });

  const save = (name, input, env = {}, available = true, existing = null) => {
    const dir = tempDir('settings-save');
    electron.userData = dir;
    if (existing) fs.writeFileSync(path.join(dir, 'settings.json'), JSON.stringify(existing));
    cases.push(caseOf(name, { input, env, encryptionAvailable: available, existingSettingsJson: existing }, () => {
      setEnv(env);
      fakeSafeStorage.available = available;
      try {
        settings.saveSettings(input);
      } finally { fakeSafeStorage.available = true; }
      const file = path.join(dir, 'settings.json');
      return { settingsJsonText: fs.readFileSync(file, 'utf8'), env: appEnv(), tmpLeft: fs.existsSync(`${file}.tmp`) };
    }, { fn: 'saveSettings' }));
  };
  const valid = settingsConfig.validateSettings({ ...settingDefaults });
  save('defaults without secrets', valid);
  save('secrets encrypted', { ...valid, AGENT_API_KEY: 'sk-new', STT_PROVIDER_API_KEY: 'gsk-new' });
  save('blank input keeps env secret', valid, { AGENT_API_KEY: ' sk-old ' });
  save('encryption unavailable with secret', { ...valid, AGENT_API_KEY: 'sk' }, {}, false);
  save('encryption unavailable without secret is fine', valid, {}, false);
  save('existing file fully replaced', { ...valid, AGENT_MODEL: 'gpt-4o' }, {}, true, { AGENT_MODEL: 'old', EXTRA: 'gone' });
  electron.userData = tempDir('userData');
  setEnv();
  writeFixture('settings_store.json', cases, { safeStorage: 'fake: encryptString(v) = Buffer("enc:" + v); file stores base64 of that' });
}

// ---------------------------------------------------------------- agent_config.json
async function recordAgentConfig() {
  const config = require(dist('providers/config.js'));
  const envModule = require(dist('env.js'));
  const { createAgentProvider } = require(dist('providers/index.js'));
  const cases = [];
  const envs = [
    ['empty', {}],
    ['key only', { AGENT_API_KEY: 'key' }],
    ['key trimmed', { AGENT_API_KEY: '  key  ' }],
    ['whitespace key', { AGENT_API_KEY: '   ' }],
    ['openai upper with spaces', { AGENT_PROVIDER: ' OPENAI ', AGENT_API_KEY: 'k' }],
    ['cursor default model', { AGENT_PROVIDER: 'cursor', AGENT_API_KEY: 'k' }],
    ['Cursor mixed case', { AGENT_PROVIDER: 'Cursor' }],
    ['cursor custom model trimmed', { AGENT_PROVIDER: 'cursor', AGENT_MODEL: ' gpt-5 ', AGENT_API_KEY: 'k' }],
    ['openai custom model', { AGENT_MODEL: 'gpt-6.2-sol', AGENT_API_KEY: 'k' }],
    ['Sol Fast tier', { AGENT_MODEL: 'gpt-6.2-sol-fast', AGENT_API_KEY: 'k' }],
    ['Sol Ultrafast tier', { AGENT_MODEL: ' gpt-6.2-sol-ultrafast ', AGENT_API_KEY: 'k' }],
    ['tier names are case-sensitive', { AGENT_MODEL: 'GPT-6.2-Sol-Fast' }],
    ['cursor keeps the tier name as its model', { AGENT_PROVIDER: 'cursor', AGENT_MODEL: 'gpt-6.2-sol-fast' }],
    ['whitespace model falls back', { AGENT_MODEL: '   ' }],
    ['blank provider falls back to openai', { AGENT_PROVIDER: '' }],
    ['whitespace provider falls back to openai', { AGENT_PROVIDER: '   ' }],
    ['unknown provider', { AGENT_PROVIDER: 'Anthropic', AGENT_API_KEY: 'k' }],
    ['removed provider claude', { AGENT_PROVIDER: 'claude' }],
    ['legacy keys ignored', { OPENAI_API_KEY: 'old', CURSOR_API_KEY: 'old' }],
    ['STT key does not count', { STT_PROVIDER_API_KEY: 'stt' }],
  ];
  for (const [name, env] of envs) {
    cases.push(caseOf(`readAgentConfig: ${name}`, { env }, () => config.readAgentConfig(env), { fn: 'readAgentConfig' }));
    cases.push(caseOf(`missingAgentKeys: ${name}`, { env }, () => config.missingAgentKeys(env), { fn: 'missingAgentKeys' }));
  }
  const missingEnvs = [
    ['empty', {}],
    ['agent key only', { AGENT_API_KEY: 'k' }],
    ['stt openai without key', { AGENT_API_KEY: 'k', STT_PROVIDER: 'openai' }],
    ['stt groq without either key', { STT_PROVIDER: 'groq' }],
    ['stt key only (auto picks openai)', { STT_PROVIDER_API_KEY: 's' }],
    ['both keys', { AGENT_API_KEY: 'k', STT_PROVIDER_API_KEY: 's' }],
    ['macos needs no stt key', { STT_PROVIDER: 'macos' }],
    ['invalid agent provider throws', { AGENT_PROVIDER: 'bad' }],
    ['invalid stt provider throws', { AGENT_API_KEY: 'k', STT_PROVIDER: 'bad' }],
  ];
  for (const [name, env] of missingEnvs) {
    cases.push(caseOf(`missingKeys (env.ts, process.env): ${name}`, { env }, () => { setEnv(env); return envModule.missingKeys(); }, { fn: 'missingKeys' }));
  }
  setEnv();
  for (const [name, env] of [['no key', {}], ['openai with key', { AGENT_API_KEY: 'k' }], ['cursor with key', { AGENT_PROVIDER: 'cursor', AGENT_API_KEY: 'k' }], ['whitespace key', { AGENT_API_KEY: ' ' }]]) {
    cases.push(await caseOfAsync(`createAgentProvider: ${name}`, { env }, async () => {
      const provider = await createAgentProvider(config.readAgentConfig(env));
      await provider.dispose();
      return { adapter: provider.constructor.name };
    }, { fn: 'createAgentProvider' }));
  }
  writeFixture('agent_config.json', cases);
}

// ---------------------------------------------------------------- transcription_config.json
async function recordTranscriptionConfig() {
  const config = require(dist('transcription/config.js'));
  const { createTranscriptionProvider } = require(dist('transcription/index.js'));
  const cases = [];
  const envs = [
    ['empty', {}],
    ['stt key selects openai', { STT_PROVIDER_API_KEY: 'key' }],
    ['whitespace stt key stays macos', { STT_PROVIDER_API_KEY: '  ' }],
    ['agent key does not count', { AGENT_API_KEY: 'key', AGENT_PROVIDER: 'openai' }],
    ['legacy keys ignored', { OPENAI_API_KEY: 'old', GROQ_API_KEY: 'old' }],
    ['auto explicit', { STT_PROVIDER: 'auto' }],
    ['AUTO with key', { STT_PROVIDER: ' AUTO ', STT_PROVIDER_API_KEY: ' k ' }],
    ['blank provider is auto', { STT_PROVIDER: '' }],
    ['whitespace provider is auto', { STT_PROVIDER: '   ', STT_PROVIDER_API_KEY: 'k' }],
    ['macos', { STT_PROVIDER: 'macos' }],
    ['macos with key', { STT_PROVIDER: 'macos', STT_PROVIDER_API_KEY: 'k' }],
    ['speech alias', { STT_PROVIDER: ' SPEECH ' }],
    ['local alias', { STT_PROVIDER: 'local' }],
    ['openai without key', { STT_PROVIDER: 'openai' }],
    ['openai with key trimmed', { STT_PROVIDER: 'OpenAI', STT_PROVIDER_API_KEY: ' secret ' }],
    ['groq without key', { STT_PROVIDER: 'groq' }],
    ['groq with key', { STT_PROVIDER: 'Groq', STT_PROVIDER_API_KEY: 'gsk' }],
    ['groq with agent key only', { STT_PROVIDER: 'groq', AGENT_API_KEY: 'agent' }],
    ['groq with whitespace key', { STT_PROVIDER: 'groq', STT_PROVIDER_API_KEY: ' ' }],
    ['unknown provider', { STT_PROVIDER: 'Whisper' }],
    ['typo provider with key', { STT_PROVIDER: 'typo', STT_PROVIDER_API_KEY: 'k' }],
  ];
  for (const [name, env] of envs) {
    cases.push(caseOf(`pickTranscriptionProvider: ${name}`, { env }, () => config.pickTranscriptionProvider(env), { fn: 'pickTranscriptionProvider' }));
    cases.push(caseOf(`readTranscriptionConfig: ${name}`, { env }, () => config.readTranscriptionConfig(env), { fn: 'readTranscriptionConfig' }));
    cases.push(caseOf(`missingTranscriptionKeys: ${name}`, { env }, () => config.missingTranscriptionKeys(env), { fn: 'missingTranscriptionKeys' }));
  }
  for (const [name, env] of [['openai no key', { STT_PROVIDER: 'openai' }], ['groq no key', { STT_PROVIDER: 'groq' }],
    ['openai key', { STT_PROVIDER: 'openai', STT_PROVIDER_API_KEY: 'k' }], ['groq key', { STT_PROVIDER: 'groq', STT_PROVIDER_API_KEY: 'k' }], ['macos', { STT_PROVIDER: 'macos' }]]) {
    cases.push(await caseOfAsync(`createTranscriptionProvider: ${name}`, { env }, async () => {
      const provider = await createTranscriptionProvider(config.readTranscriptionConfig(env));
      await provider.dispose();
      return { adapter: provider.constructor.name };
    }, { fn: 'createTranscriptionProvider' }));
  }
  writeFixture('transcription_config.json', cases);
}

// ---------------------------------------------------------------- constrain_overlay.json
function recordConstrainOverlay() {
  const { constrainOverlay } = require(dist('overlay-layout.js'));
  const areas = [
    ['primary 1920x1080', { x: 0, y: 0, width: 1920, height: 1080 }],
    ['menu-bar offset 1440x875 at y=25', { x: 0, y: 25, width: 1440, height: 875 }],
    ['left display at negative x', { x: -1920, y: 0, width: 1920, height: 1080 }],
    ['display above at negative y', { x: 0, y: -1080, width: 1920, height: 1040 }],
    ['right display offset', { x: 1920, y: 120, width: 2560, height: 1400 }],
    ['tiny 400x300', { x: 0, y: 0, width: 400, height: 300 }],
  ];
  const bounds = [
    ['inside', { x: 100, y: 100, width: 640, height: 400 }],
    ['overflows right and bottom', { x: 1800, y: 1000, width: 640, height: 400 }],
    ['negative origin far away', { x: -5000, y: -5000, width: 640, height: 400 }],
    ['oversize', { x: 10, y: 10, width: 5000, height: 3000 }],
    ['fractional', { x: 10.5, y: 20.25, width: 640.5, height: 400.75 }],
    ['zero size', { x: 50, y: 60, width: 0, height: 0 }],
  ];
  const cases = [];
  for (const [areaName, workArea] of areas) {
    for (const [boundsName, b] of bounds) {
      cases.push(caseOf(`${areaName} / ${boundsName}`, { bounds: b, workArea }, () => constrainOverlay(b, workArea)));
    }
  }
  cases.push(caseOf('exact fit', { bounds: { x: 0, y: 0, width: 1920, height: 1080 }, workArea: areas[0][1] }, () => constrainOverlay({ x: 0, y: 0, width: 1920, height: 1080 }, areas[0][1])));
  cases.push(caseOf('negative size bounds', { bounds: { x: 100, y: 100, width: -10, height: -20 }, workArea: areas[0][1] }, () => constrainOverlay({ x: 100, y: 100, width: -10, height: -20 }, areas[0][1])));
  cases.push(caseOf('right edge exactly', { bounds: { x: 1280, y: 680, width: 640, height: 400 }, workArea: areas[0][1] }, () => constrainOverlay({ x: 1280, y: 680, width: 640, height: 400 }, areas[0][1])));
  writeFixture('constrain_overlay.json', cases);
}

// ---------------------------------------------------------------- bounded_text.json
function recordBoundedText() {
  const { boundedText } = require(dist('meeting-history.js'));
  const cases = [];
  const add = (name, text, max, label, optional) => {
    const input = { text, max, label, optional };
    cases.push(caseOf(name, input, () => boundedText(decode(text), max, label, optional)));
  };
  add('plain', 'hello', 160, 'Title', false);
  add('trimmed', '  hi  ', 160, 'Title', false);
  add('empty required', '', 160, 'Title', false);
  add('whitespace required', ' \t\n ', 160, 'Title', false);
  add('empty optional', '', 120000, 'Notes', true);
  add('whitespace optional returns empty', '   ', 8000, 'Mode instructions', true);
  add('exactly max', 'x'.repeat(60), 60, 'Mode name', false);
  add('max + 1', 'x'.repeat(61), 60, 'Mode name', false);
  add('max + 1 optional', 'x'.repeat(8001), 8000, 'Mode instructions', true);
  add('exactly max optional', 'x'.repeat(8000), 8000, 'Mode instructions', true);
  add('length checked before trim', '  a  ', 3, 'Title', false);
  add('padded exactly max', ' abc ', 5, 'Title', false);
  add('number', 42, 160, 'Title', false);
  add('null', null, 160, 'Title', false);
  add('undefined', UNDEFINED, 160, 'Title', false);
  add('undefined optional', UNDEFINED, 160, 'Notes', true);
  add('boolean', true, 160, 'Title', false);
  add('array', ['a'], 160, 'Title', false);
  add('object', {}, 160, 'Title', false);
  add('astral char counts 2 units (max 1)', '😀', 1, 'Title', false);
  add('astral char counts 2 units (max 2)', '😀', 2, 'Title', false);
  add('80 astral chars in 160', '😀'.repeat(80), 160, 'Title', false);
  add('81 astral chars in 160', '😀'.repeat(81), 160, 'Title', false);
  add('combining sequence counts each unit', 'é'.repeat(30), 60, 'Mode name', false);
  add('31 combining sequences exceed 60', 'é'.repeat(31), 60, 'Mode name', false);
  add('non-breaking space is trimmed', ' name ', 160, 'Title', false);
  add('only non-breaking spaces required', '  ', 160, 'Title', false);
  add('ideographic space trimmed', '　会議　', 160, 'Title', false);
  add('zero-width space is not whitespace', '​', 160, 'Title', false);
  add('BOM is trimmed', '﻿Title', 160, 'Title', false);
  add('max 0 optional empty', '', 0, 'Label', true);
  add('label with max formatting', 'x'.repeat(121), 120, 'Some label', false);
  writeFixture('bounded_text.json', cases);
}

// ---------------------------------------------------------------- wav.json
function wavBuffer(dataBytes, fill, { rate = 48_000, channels = 2, headerFill = null } = {}) {
  const header = Buffer.alloc(44);
  header.write('RIFF', 0, 'ascii');
  header.writeUInt32LE(36 + dataBytes, 4);
  header.write('WAVE', 8, 'ascii');
  header.write('fmt ', 12, 'ascii');
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(channels, 22);
  header.writeUInt32LE(rate, 24);
  header.writeUInt32LE(rate * channels * 2, 28);
  header.writeUInt16LE(channels * 2, 32);
  header.writeUInt16LE(16, 34);
  header.write('data', 36, 'ascii');
  header.writeUInt32LE(dataBytes, 40);
  if (headerFill !== null) header.fill(headerFill);
  const data = Buffer.alloc(dataBytes);
  if (fill) fill(data);
  return Buffer.concat([header, data]);
}
function recordWav() {
  const wav = require(dist('wav.js'));
  const sineAt = (amplitude) => (data) => {
    for (let i = 0; i + 1 < data.length; i += 2) data.writeInt16LE(Math.round(amplitude * Math.sin((i / 2) * 0.05)), i);
  };
  const constant = (sample) => (data) => { for (let i = 0; i + 1 < data.length; i += 2) data.writeInt16LE(sample, i); };
  const lastSample = (sample) => (data) => { data.writeInt16LE(sample, data.length - (data.length % 2) - 2); };
  const firstSample = (sample) => (data) => { data.writeInt16LE(sample, 0); };
  const specs = [
    ['empty file', Buffer.alloc(0)],
    ['header only', wavBuffer(0)],
    ['43 bytes', Buffer.alloc(43)],
    ['short loud 23038 data bytes', wavBuffer(23_038, constant(10_000))],
    ['loud 23039 data bytes (odd, below 0.12 s)', wavBuffer(23_039, constant(10_000))],
    ['loud 23040 data bytes (0.12 s at 48 kHz stereo)', wavBuffer(23_040, constant(10_000))],
    ['loud 38398 data bytes', wavBuffer(38_398, constant(10_000))],
    ['loud 38399 data bytes (odd, below 0.2 s)', wavBuffer(38_399, constant(10_000))],
    ['loud 38400 data bytes (0.2 s)', wavBuffer(38_400, sineAt(20_000))],
    ['silent 38400', wavBuffer(38_400)],
    ['quiet constant 119', wavBuffer(38_400, constant(119))],
    ['constant 120', wavBuffer(38_400, constant(120))],
    ['constant -119', wavBuffer(38_400, constant(-119))],
    ['constant -120', wavBuffer(38_400, constant(-120))],
    ['single -32768 sample at start', wavBuffer(38_400, firstSample(-32_768))],
    ['single 120 sample at the very end', wavBuffer(38_400, lastSample(120))],
    ['single 119 sample at the very end', wavBuffer(38_400, lastSample(119))],
    ['quiet sine peak 100', wavBuffer(38_400, sineAt(100))],
    ['odd trailing byte is ignored', (() => { const b = wavBuffer(38_401); b[b.length - 1] = 0x7f; return b; })()],
    ['loud bytes only in header are ignored', wavBuffer(38_400, null, { headerFill: 0x7f })],
    ['16 kHz mono header with 38400 loud bytes (header is ignored)', wavBuffer(38_400, constant(5_000), { rate: 16_000, channels: 1 })],
    ['16 kHz mono 1 s silent except one 200 sample (32000 bytes)', wavBuffer(32_000, lastSample(200), { rate: 16_000, channels: 1 })],
    ['loud 23040 bytes passes wavHasAudio but not assert', wavBuffer(23_040, sineAt(8_000))],
  ];
  const cases = [];
  const wavs = {};
  for (const [name, buffer] of specs) {
    const file = path.join(tempDir('wav'), 'clip.wav');
    fs.writeFileSync(file, buffer);
    wavs[name] = buffer.toString('base64');
    const input = { wav: name, bytes: buffer.length, dataBytes: Math.max(0, buffer.length - 44) };
    cases.push(caseOf(`wavHasAudio: ${name}`, input, () => wav.wavHasAudio(file), { fn: 'wavHasAudio' }));
    cases.push(caseOf(`assertWavHasAudio: ${name}`, input, () => { wav.assertWavHasAudio(file); }, { fn: 'assertWavHasAudio' }));
  }
  writeFixture('wav.json', cases, { note: 'input.wav names an entry of the stamp-level `wavs` map (base64 file bytes). assertWavHasAudio output null = returned without throwing.', wavs });
}

// ---------------------------------------------------------------- agent_requests.json
async function recordAgentRequests() {
  const { AgentService } = require(dist('providers/service.js'));
  let captured = [];
  let scripted = [];
  AgentService.prototype.answer = async function (request, onText) {
    captured.push({
      keys: Object.keys(request),
      instructions: request.instructions,
      text: request.text === undefined ? null : request.text,
      imageCount: request.images ? request.images.length : 0,
      images: request.images ? request.images.map((image) => ({ mimeType: image.mimeType, data: image.data })) : null,
    });
    const answer = scripted.length ? scripted.shift() : `answer-${captured.length}`;
    onText(answer);
    return answer;
  };
  const agent = require(dist('agent.js'));
  const png = Buffer.from('fake-png-bytes');
  const shotDir = tempDir('screens');
  const pngPath = path.join(shotDir, 'screen.png');
  fs.writeFileSync(pngPath, png);

  const libraries = {
    empty: { files: [], text: null, legacyFiles: {} },
    docsAndNotes: {
      files: [
        { id: 'ref-a', name: 'agenda.md', path: 'agenda.md', size: 40, addedAt: '2026-01-01T00:00:00.000Z', text: 'Agenda: launch review on Friday.\n"Quoted" line' },
        { id: 'ref-b', name: 'pricing.pdf', path: 'pricing.pdf', size: 99, addedAt: '2026-01-01T00:00:00.000Z', text: 'Price is 500 dollars.' },
        { id: 'ref-bad', name: 'broken.docx', path: 'broken.docx', size: 0, addedAt: '2026-01-01T00:00:00.000Z', error: 'Invalid DOCX: no document content found.' },
      ],
      text: '  User note: speak slowly.  ',
      legacyFiles: {},
    },
    notesOnly: { files: [], text: 'Only notes here.', legacyFiles: {} },
    legacyReference: {
      files: [{ id: 'ref-legacy', name: 'legacy.txt', path: 'legacy.txt', size: 12, addedAt: '2026-01-01T00:00:00.000Z' }],
      text: null,
      legacyFiles: { 'legacy.txt': '  Legacy reference text read from disk.  ' },
    },
    missingLegacy: {
      files: [{ id: 'ref-gone', name: 'gone.txt', path: 'gone.txt', size: 12, addedAt: '2026-01-01T00:00:00.000Z' }],
      text: null,
      legacyFiles: {},
    },
    oversized: {
      files: [{ id: 'ref-big', name: 'big.txt', path: 'big.txt', size: 100000, addedAt: '2026-01-01T00:00:00.000Z', text: filler(100_000, 'b') }],
      text: filler(20_001, 'n'),
      legacyFiles: {},
    },
  };
  const originalCwd = process.cwd();
  function installLibrary(name) {
    const library = libraries[name];
    const dir = tempDir(`library-${name}`);
    electron.userData = dir;
    if (library.files.length) fs.writeFileSync(path.join(dir, 'context-files.json'), JSON.stringify(library.files, null, 2));
    if (library.text !== null) fs.writeFileSync(path.join(dir, 'context-text.json'), JSON.stringify(library.text));
    for (const [file, content] of Object.entries(library.legacyFiles)) fs.writeFileSync(path.join(dir, file), content);
    process.chdir(dir); // legacy references use relative paths so no temp path leaks into fixtures
  }
  const cases = [];
  async function capture(name, fnName, library, env, input, call) {
    installLibrary(library);
    setEnv(env);
    captured = [];
    const item = await caseOfAsync(name, { library, env, ...input }, async () => {
      const result = await call();
      return { result, requests: captured };
    }, { fn: fnName });
    if (item.error) item.requestsBeforeError = captured;
    cases.push(item);
    process.chdir(originalCwd);
    setEnv();
  }
  const ask = (name, library, input, env = {}) => capture(name, 'askWithContext', library, env, { args: input }, () => {
    const decoded = decode(input);
    if (decoded.screenshot) decoded.screenshot = pngPath;
    return agent.askWithContext(decoded, () => {});
  });
  const turns = (count, answerLength = 20) => Array.from({ length: count }, (_, i) => ({ question: `Question ${i + 1}?`, answer: filler(answerLength, `a${i + 1}_`) }));

  await ask('question only', 'empty', { question: 'What is the deadline?' });
  await ask('question with transcript', 'empty', { question: 'What did Ana say?', transcript: 'Ana: the rollout slips to Friday.' });
  await ask('empty question adds latest-actionable rule', 'empty', { question: '', transcript: 'Can someone summarize the plan?' });
  await ask('empty transcript string is kept', 'empty', { question: 'Q', transcript: '' });
  await ask('mode instructions', 'empty', { question: 'Q', mode: 'Act as an interview coach.' });
  await ask('empty mode string is filtered', 'empty', { question: 'Q', mode: '' });
  await ask('smart', 'empty', { question: 'Q', smart: true });
  await ask('smart with mode and empty question', 'empty', { question: '', mode: 'Mode text.', smart: true });
  await ask('history empty array', 'empty', { question: 'Q', history: [] });
  await ask('history 3 turns', 'empty', { question: 'Q', history: turns(3) });
  await ask('history 10 turns keeps last 8', 'empty', { question: 'Q', history: turns(10) });
  {
    const long = turns(2, 24_010);
    long[1].answer = withAstralAt(long[1].answer, 23_999); // straddles the 24,000 cut
    await ask('history answers cut to 24000 UTF-16 units (astral char split at the cut)', 'empty', { question: 'Q', history: long });
  }
  await ask('history extra fields are dropped', 'empty', { question: 'Q', history: [{ question: 'a', answer: 'b', at: 1 }] });
  {
    const transcript = withAstralAt(filler(80_010, 'w'), 9); // slice(-80000) starts at index 10, the low surrogate
    await ask('transcript over 80000 keeps the last 80000 units (astral char split at the cut)', 'empty', { question: 'Q', transcript });
    await ask('archive keeps the whole transcript, ignores mode, references and coding rules', 'docsAndNotes',
      { question: 'When did we discuss pricing?', transcript, mode: 'Ignored mode.', referenceIds: ['ref-a'], archive: true });
  }
  await ask('archive with smart and empty question', 'empty', { question: '', transcript: 'Saved meetings JSON', archive: true, smart: true });
  await ask('references: all documents and notes', 'docsAndNotes', { question: 'Q' });
  await ask('references: empty selection keeps notes only', 'docsAndNotes', { question: 'Q', referenceIds: [] });
  await ask('references: one selected document', 'docsAndNotes', { question: 'Q', referenceIds: ['ref-b'] });
  await ask('references: errored document never included', 'docsAndNotes', { question: 'Q', referenceIds: ['ref-bad'] });
  await ask('references: notes only library', 'notesOnly', { question: 'Q', referenceIds: [] });
  await ask('references: legacy file without snapshot is read from disk', 'legacyReference', { question: 'Q' });
  await ask('references: missing legacy file', 'missingLegacy', { question: 'Q' });
  await ask('references: context over 120000 characters', 'oversized', { question: 'Q' });
  await ask('screenshot attached', 'empty', { question: 'What is on screen?', screenshot: 'screen.png' });
  await ask('screenshot with references and transcript', 'docsAndNotes', { question: 'Q', transcript: 'T', screenshot: 'screen.png', referenceIds: ['ref-a'] });
  await ask('JSON escaping of quotes, newlines, U+2028, html and emoji', 'empty',
    { question: 'Say "hi"\n\tthen \\ stop next </script> 😀 \u0007', transcript: 'línea ünicode 日本語' });
  await ask('every field', 'docsAndNotes', { question: 'Q', transcript: 'T', history: turns(1), mode: 'M', referenceIds: ['ref-a'], smart: true, screenshot: 'screen.png' });
  for (const language of ['pt-BR', 'ja-JP', 'xx', 'toString']) {
    await ask(`OUTPUT_LANGUAGE=${language}`, 'empty', { question: 'Q' }, { OUTPUT_LANGUAGE: language });
  }

  const shot = (fnName, call) => async (name, library, referenceIds, mode, env = {}) => capture(name, fnName, library, env,
    { args: { pngPath: 'screen.png', pngBase64: png.toString('base64'), referenceIds: referenceIds ?? UNDEFINED, modeInstructions: mode ?? UNDEFINED } },
    () => call(pngPath, () => {}, referenceIds, mode));
  for (const [fnName, call] of [['askFromScreenshot', agent.askFromScreenshot], ['askFromFullScreenshot', agent.askFromFullScreenshot]]) {
    const run = shot(fnName, call);
    await run(`${fnName}: no context`, 'empty');
    await run(`${fnName}: with all references`, 'docsAndNotes');
    await run(`${fnName}: empty selection (notes only)`, 'docsAndNotes', []);
    await run(`${fnName}: one reference`, 'docsAndNotes', ['ref-a']);
    await run(`${fnName}: mode without context`, 'empty', [], 'Explain code with tests and complexity.');
    await run(`${fnName}: mode with context`, 'docsAndNotes', undefined, 'Coding interview mode.');
    await run(`${fnName}: empty mode string is filtered`, 'empty', undefined, '');
    await run(`${fnName}: OUTPUT_LANGUAGE does not apply`, 'empty', undefined, undefined, { OUTPUT_LANGUAGE: 'pt-BR' });
  }
  {
    const name = 'askFromScreenshot: missing file';
    installLibrary('empty');
    captured = [];
    const item = await caseOfAsync(name, { library: 'empty', env: {}, args: { pngPath: 'missing.png' } },
      () => agent.askFromScreenshot(path.join(shotDir, 'missing.png'), () => {}), { fn: 'askFromScreenshot', engineDependent: true });
    if (item.error) item.error = item.error.replace(shotDir, '<dir>');
    cases.push(item);
    process.chdir(originalCwd);
  }

  const notes = async (name, transcript, env = {}, answers = []) => {
    scripted = [...answers];
    await capture(name, 'generateMeetingNotes', 'empty', env, { args: { transcript }, scriptedAnswers: answers },
      () => agent.generateMeetingNotes(transcript));
    scripted = [];
  };
  await notes('short transcript: one request, its answer is returned', 'Ana: ship Friday. Bo: I own QA.');
  await notes('empty transcript: no request, empty result', '');
  await notes('whitespace transcript is still sent', '   ');
  await notes('exactly 60000 units: one section', filler(60_000, 's'));
  await notes('130000 units: three sections plus a combining request (astral char split at 60000)',
    withAstralAt(filler(130_000, 's'), 59_999), {}, ['Notes part 1', 'Notes "part" 2', 'Notes part 3', 'Combined notes']);
  await notes('60001 units: two sections, empty section answers are kept', filler(60_001, 's'), {}, ['', 'second', 'combined']);
  await notes('OUTPUT_LANGUAGE=de-DE', 'Kurzes Meeting.', { OUTPUT_LANGUAGE: 'de-DE' });
  await notes('OUTPUT_LANGUAGE=ko-KR with two sections', filler(60_010, 'k'), { OUTPUT_LANGUAGE: 'ko-KR' }, ['a', 'b', 'c']);

  electron.userData = tempDir('userData');
  writeFixture('agent_requests.json', cases, {
    note: 'requests[] are the AgentRequest objects passed to AgentService.answer; `keys` lists own properties in order (signal and images may be present with value undefined); text null = undefined. The fake service returns `answer-<n>` unless scriptedAnswers is given. Library files are written to userData as context-files.json / context-text.json; legacyFiles are written next to them and referenced by relative path.',
    libraries,
  });
}

// ---------------------------------------------------------------- openai_adapter.json
async function recordOpenAiAdapter() {
  const { OpenAIProvider } = require(dist('providers/openai.js'));
  const { readAgentConfig } = require(dist('providers/config.js'));
  const sse = (chunks) => chunks.map((chunk) => `data: ${typeof chunk === 'string' ? chunk : JSON.stringify(chunk)}\n\n`).join('');
  const chunk = (choices, extra = {}) => ({ id: 'chatcmpl-1', object: 'chat.completion.chunk', created: 1700000000, model: 'gpt-4.1-mini', choices, ...extra });
  const delta = (d, finish = null) => chunk([{ index: 0, delta: d, finish_reason: finish }]);
  const stream = (...chunks) => ({ status: 200, headers: { 'content-type': 'text/event-stream' }, body: sse(chunks) + 'data: [DONE]\n\n' });
  const json = (status, value) => ({ status, headers: { 'content-type': 'application/json' }, body: JSON.stringify(value) });
  const REQ = { instructions: 'Answer briefly.', text: 'Transcript text' };
  const scenarios = [
    ['normal stream', {}, REQ, [stream(delta({ role: 'assistant', content: '' }), delta({ content: ' Hello' }), delta({ content: ' world ' }), delta({}, 'stop'))]],
    ['text and image', {}, { instructions: 'Look.', text: 'Context', images: [{ mimeType: 'image/png', data: 'cG5n' }] }, [stream(delta({ content: 'Seen' }), delta({}, 'stop'))]],
    ['image only, no text part', {}, { instructions: 'Screenshot only', images: [{ mimeType: 'image/png', data: 'cG5n' }, { mimeType: 'image/jpeg', data: 'anBn' }] }, [stream(delta({ content: 'B' }), delta({}, 'stop'))]],
    ['instructions only sends empty user content', {}, { instructions: 'Only system' }, [stream(delta({ content: 'ok' }), delta({}, 'stop'))]],
    ['empty text string is omitted', {}, { instructions: 'I', text: '' }, [stream(delta({ content: 'ok' }), delta({}, 'stop'))]],
    ['refusal', {}, REQ, [stream(delta({ refusal: 'No' }))]],
    ['refusal after content', {}, REQ, [stream(delta({ content: 'Partial' }), delta({ refusal: 'I cannot' }))]],
    ['length with partial content', {}, REQ, [stream(delta({ content: 'partial' }, 'length'))]],
    ['length on a later empty chunk', {}, REQ, [stream(delta({ content: 'abc' }), delta({}, 'length'))]],
    ['content filter', {}, REQ, [stream(delta({}, 'content_filter'))]],
    ['content filter after content', {}, REQ, [stream(delta({ content: 'Some' }), delta({ content: ' text' }, 'content_filter'))]],
    ['empty stream', {}, REQ, [stream(delta({}))]],
    ['no chunks at all', {}, REQ, [{ status: 200, headers: { 'content-type': 'text/event-stream' }, body: 'data: [DONE]\n\n' }]],
    ['whitespace-only content', {}, REQ, [stream(delta({ content: '   ' }), delta({ content: '\n' }), delta({}, 'stop'))]],
    ['usage chunk with no choices is skipped', {}, REQ, [stream(delta({ content: 'Hi' }), delta({}, 'stop'), chunk([], { usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 } }))]],
    ['content after stop is still appended', {}, REQ, [stream(delta({ content: 'A' }), delta({}, 'stop'), delta({ content: 'B' }))]],
    ['unicode content split across chunks', {}, REQ, [stream(delta({ content: 'Olá ' }), delta({ content: '日本 😀' }), delta({}, 'stop'))]],
    ['HTTP 401 JSON error', {}, REQ, [json(401, { error: { message: 'Incorrect API key provided.', type: 'invalid_request_error', code: 'invalid_api_key' } })]],
    ['HTTP 401 plain text', {}, REQ, [{ status: 401, headers: { 'content-type': 'text/plain' }, body: 'invalid key' }]],
    ['HTTP 400 unsupported parameter', { AGENT_MODEL: 'gpt-5.4-mini' }, REQ, [json(400, { error: { message: "Unsupported value: 'reasoning_effort' does not support 'none' with this model.", type: 'invalid_request_error', param: 'reasoning_effort' } })]],
    ['HTTP 404 model not found', { AGENT_MODEL: 'no-such-model' }, REQ, [json(404, { error: { message: 'The model `no-such-model` does not exist.', type: 'invalid_request_error' } })]],
    ['HTTP 500 twice (one retry, then fail)', {}, REQ, [json(500, { error: { message: 'Server error' } }), json(500, { error: { message: 'Server error again' } })]],
    ['HTTP 500 then success', {}, REQ, [json(500, { error: { message: 'Server error' } }), stream(delta({ content: 'Recovered' }), delta({}, 'stop'))]],
    ['HTTP 429 then success', {}, REQ, [json(429, { error: { message: 'Rate limit' } }), stream(delta({ content: 'After limit' }), delta({}, 'stop'))]],
    ['network error twice', {}, REQ, [{ throw: 'fetch failed' }, { throw: 'fetch failed' }]],
    ['error event inside the stream', {}, REQ, [{ status: 200, headers: { 'content-type': 'text/event-stream' }, body: sse([delta({ content: 'Hi' }), { error: { message: 'Stream broke', type: 'server_error' } }]) }]],
    ['malformed SSE data', {}, REQ, [{ status: 200, headers: { 'content-type': 'text/event-stream' }, body: 'data: {not json}\n\n' }]],
  ];
  for (const model of ['gpt-6.2-sol', 'gpt-6.1-terra', 'gpt-6-luna', 'gpt-6.2-astra', 'gpt-5.4-mini', 'gpt-4.1-mini', 'custom-model', 'GPT-5.4-MINI']) {
    scenarios.push([`reasoning_effort for ${model}`, { AGENT_MODEL: model }, { instructions: 'Meeting mode', text: 'Transcript', images: [{ mimeType: 'image/png', data: 'cG5n' }] }, [stream(delta({ content: 'Answer' }), delta({}, 'stop'))]]);
  }
  // The Sol speed tiers: Fast is Chat Completions with service_tier, Ultrafast is streaming Responses.
  const FAST = { AGENT_MODEL: 'gpt-6.2-sol-fast' };
  const ULTRA = { AGENT_MODEL: 'gpt-6.2-sol-ultrafast' };
  const IMAGE_REQ = { instructions: 'Answer', text: 'Question', images: [{ mimeType: 'image/png', data: 'cG5n' }, { mimeType: 'image/jpeg', data: 'anBn' }] };
  const responses = (...events) => ({ status: 200, headers: { 'content-type': 'text/event-stream' }, body: events.map((event) => `event: ${event.type}\ndata: ${JSON.stringify(event)}\n\n`).join('') });
  const textDelta = (text) => ({ type: 'response.output_text.delta', delta: text });
  const completed = { type: 'response.completed', response: { service_tier: 'ultrafast' } };
  scenarios.push(
    ['fast: service tier and low effort', FAST, IMAGE_REQ, [stream(delta({ content: 'Fast answer' }), delta({}, 'stop'))]],
    ['ultrafast: text and images', ULTRA, IMAGE_REQ, [responses(textDelta('Ultrafast'), textDelta(' answer'), completed)]],
    ['ultrafast: text only', ULTRA, REQ, [responses(textDelta(' Hello '), completed)]],
    ['ultrafast: instructions only sends empty content', ULTRA, { instructions: 'Only system' }, [responses(textDelta('ok'), completed)]],
    ['ultrafast: other events are ignored', ULTRA, REQ, [responses({ type: 'response.created', response: {} }, { type: 'response.in_progress' }, textDelta('A'), { type: 'response.output_text.done', text: 'A' }, completed)]],
    ['ultrafast: nothing after completed is read', ULTRA, REQ, [responses(textDelta('A'), completed, textDelta('B'))]],
    ['ultrafast: refusal delta', ULTRA, REQ, [responses(textDelta('Partial'), { type: 'response.refusal.delta', delta: 'No' })]],
    ['ultrafast: refusal done', ULTRA, REQ, [responses({ type: 'response.refusal.done', refusal: 'No' })]],
    ['ultrafast: incomplete by content filter', ULTRA, REQ, [responses(textDelta('Partial'), { type: 'response.incomplete', response: { incomplete_details: { reason: 'content_filter' } } })]],
    ['ultrafast: incomplete by token limit', ULTRA, REQ, [responses(textDelta('Partial'), { type: 'response.incomplete', response: { incomplete_details: { reason: 'max_output_tokens' } } })]],
    ['ultrafast: incomplete without details', ULTRA, REQ, [responses({ type: 'response.incomplete', response: {} })]],
    ['ultrafast: failed with a message', ULTRA, REQ, [responses({ type: 'response.failed', response: { error: { message: 'Tier not available.' } } })]],
    ['ultrafast: failed without a message', ULTRA, REQ, [responses({ type: 'response.failed', response: { error: null } })]],
    ['ultrafast: error event', ULTRA, REQ, [responses({ type: 'error', message: 'Too many requests', code: 'rate_limit' })]],
    ['ultrafast: completed with no text', ULTRA, REQ, [responses(completed)]],
    ['ultrafast: completed with whitespace', ULTRA, REQ, [responses(textDelta('  \n'), completed)]],
    ['ultrafast: stream ends before completion', ULTRA, REQ, [responses(textDelta('Partial'))]],
    ['ultrafast: [DONE] before completion', ULTRA, REQ, [{ status: 200, headers: { 'content-type': 'text/event-stream' }, body: `data: ${JSON.stringify(textDelta('Partial'))}\n\ndata: [DONE]\n\n` }]],
    ['ultrafast: HTTP 403 no access', ULTRA, REQ, [json(403, { error: { message: 'Project does not have access to this tier.' } })]],
    ['ultrafast: HTTP 500 then success', ULTRA, REQ, [json(500, { error: { message: 'Server error' } }), responses(textDelta('Recovered'), completed)]],
    ['ultrafast: error object inside the stream (HTTP-style)', ULTRA, REQ, [{ status: 200, headers: { 'content-type': 'text/event-stream' }, body: `data: ${JSON.stringify({ error: { message: 'Stream broke' } })}\n\n` }]],
  );
  const KEEP_HEADERS = ['authorization', 'content-type', 'accept', 'x-stainless-retry-count', 'x-stainless-timeout'];
  const originalFetch = globalThis.fetch;
  const cases = [];
  for (const [name, env, request, responses] of scenarios) {
    const calls = [];
    const queue = [...responses];
    globalThis.fetch = async (url, init) => {
      const headers = new Headers(init.headers);
      calls.push({
        url: String(url),
        method: init.method,
        headers: Object.fromEntries(KEEP_HEADERS.filter((key) => headers.has(key)).map((key) => [key, headers.get(key)])),
        body: JSON.parse(init.body),
      });
      const next = queue.shift();
      if (!next) throw new Error('no scripted response left');
      if (next.throw) throw new TypeError(next.throw);
      return new Response(next.body, { status: next.status, headers: next.headers });
    };
    const updates = [];
    const logged = [];
    const { error: consoleError, warn: consoleWarn } = console;
    console.error = (...args) => logged.push(args.map(String).join(' '));
    console.warn = console.error;
    // Constructed without a client so the original defaults apply: api.openai.com, timeout 60 s, maxRetries 1 (openai.ts:20-25).
    const provider = new OpenAIProvider(readAgentConfig({ AGENT_API_KEY: 'test-key', ...env }));
    const engineDependent = /HTTP|network|malformed|error event/.test(name);
    const item = await caseOfAsync(name, { env: { AGENT_API_KEY: 'test-key', ...env }, request, responses }, async () => {
      const result = await provider.answer(request, (text) => updates.push(text));
      return { result };
    }, engineDependent ? { engineDependent: true } : {});
    console.error = consoleError;
    console.warn = consoleWarn;
    item.onText = updates;
    item.httpCalls = calls;
    if (logged.length) item.sdkConsole = logged;
    cases.push(item);
    await provider.dispose();
  }
  globalThis.fetch = originalFetch;
  writeFixture('openai_adapter.json', cases, {
    openaiSdk: OPENAI_VERSION,
    note: 'Requests were captured from globalThis.fetch with the provider constructed exactly as in production. httpCalls[].headers keeps only stable headers. Error messages of engineDependent cases are produced by the openai SDK version above.',
  });
}

// ---------------------------------------------------------------- cloud_stt.json
async function recordCloudStt() {
  const { CloudTranscriptionProvider } = require(dist('transcription/cloud.js'));
  const { readTranscriptionConfig } = require(dist('transcription/config.js'));
  const cases = [];
  const smallWav = wavBuffer(84, (data) => { for (let i = 0; i < data.length; i++) data[i] = i; });
  const scenario = async (name, { env = { STT_PROVIDER_API_KEY: 'key' }, wav = smallWav, fileName = 'clip.wav', allowEmpty = false, response, dispose = false, engineDependent = false }) => {
    setEnv(env);
    const file = path.join(tempDir('stt'), fileName);
    fs.writeFileSync(file, wav);
    const calls = [];
    const config = readTranscriptionConfig(env);
    const provider = new CloudTranscriptionProvider(config, async (url, init) => {
      const form = [];
      for (const [key, value] of init.body.entries()) {
        form.push(typeof value === 'string' ? [key, value]
          : [key, { fileName: value.name, type: value.type, size: value.size, base64: Buffer.from(await value.arrayBuffer()).toString('base64') }]);
      }
      calls.push({ url, method: init.method, headers: init.headers, hasSignal: Boolean(init.signal), form });
      if (response.throw !== undefined) throw response.throw === 'non-error' ? 'boom' : new Error(response.throw);
      return new Response(response.body, { status: response.status ?? 200, headers: response.headers ?? { 'content-type': 'application/json' } });
    });
    if (dispose) await provider.dispose();
    const item = await caseOfAsync(name, { env, fileName, wavBase64: wav.toString('base64'), allowEmpty, disposedFirst: dispose, response }, async () => ({ text: await provider.transcribe(file, allowEmpty) }), engineDependent ? { engineDependent: true } : {});
    item.httpCalls = calls;
    cases.push(item);
    await provider.dispose();
  };
  const ok = (text) => ({ status: 200, body: JSON.stringify({ text }) });
  await scenario('openai ok trims text', { response: ok(' Hello meeting. ') });
  await scenario('groq ok', { env: { STT_PROVIDER: 'groq', STT_PROVIDER_API_KEY: 'gsk-key' }, response: ok('Olá') });
  await scenario('file name comes from the path', { fileName: 'chunk-0007.wav', response: ok('x') });
  await scenario('extra JSON fields ignored', { response: { status: 200, body: JSON.stringify({ text: 'Hi', language: 'en', duration: 1.2 }) } });
  await scenario('whitespace text rejected', { response: ok('   ') });
  await scenario('whitespace text allowed when allowEmpty', { allowEmpty: true, response: ok('   ') });
  await scenario('missing text field', { response: { status: 200, body: JSON.stringify({ result: 'x' }) } });
  await scenario('non-string text', { response: { status: 200, body: JSON.stringify({ text: 123 }) } });
  await scenario('JSON null', { response: { status: 200, body: 'null' } });
  await scenario('JSON null allowed when allowEmpty', { allowEmpty: true, response: { status: 200, body: 'null' } });
  await scenario('non-JSON body', { response: { status: 200, body: 'bad json', headers: { 'content-type': 'text/plain' } }, engineDependent: true });
  await scenario('HTTP 401', { response: { status: 401, body: 'invalid key', headers: { 'content-type': 'text/plain' } } });
  await scenario('HTTP 500 body cut to 400 characters', { response: { status: 500, body: filler(450, 'e'), headers: { 'content-type': 'text/plain' } } });
  await scenario('HTTP 413 JSON body', { response: { status: 413, body: JSON.stringify({ error: { message: 'File too large' } }) } });
  await scenario('HTTP 429 even with allowEmpty', { allowEmpty: true, response: { status: 429, body: '' } });
  await scenario('network error', { response: { throw: 'socket hang up' } });
  await scenario('non-Error thrown', { response: { throw: 'non-error' } });
  await scenario('empty WAV (44 bytes) never uploads', { wav: wavBuffer(0), response: ok('never') });
  await scenario('0-byte file never uploads', { wav: Buffer.alloc(0), response: ok('never') });
  await scenario('45-byte WAV uploads', { wav: wavBuffer(1), response: ok('tiny') });
  await scenario('disposed provider cancels before reading', { dispose: true, response: ok('never') });
  for (const language of [UNDEFINED, '', 'pt-BR', 'zh-CN', 'en', 'xx-YY', 'ja-JP-u-ca-japanese']) {
    const env = { STT_PROVIDER_API_KEY: 'key', ...(language === UNDEFINED ? {} : { MEETING_AUDIO_LANGUAGE: language }) };
    await scenario(`language from MEETING_AUDIO_LANGUAGE=${language === UNDEFINED ? 'unset' : JSON.stringify(language)}`, { env, response: ok('x') });
  }
  setEnv();
  writeFixture('cloud_stt.json', cases, { note: 'httpCalls[].form lists FormData entries in order; file entries show name/type/size/base64. Language comes from process.env.MEETING_AUDIO_LANGUAGE at call time.' });
}

// ---------------------------------------------------------------- meeting_modes.json
function parseOrText(text) {
  try { return JSON.parse(text); } catch { return { unparsedText: text }; }
}
function recordMeetingModes() {
  const { MeetingModes } = require(dist('meeting-modes.js'));
  const cases = [];
  const fresh = new MeetingModes(path.join(tempDir('modes'), 'meeting-modes.json'));
  fresh.load();
  cases.push({ name: 'list() on a fresh install', input: { modesJson: null }, output: fresh.list() });
  cases.push({ name: 'active() on a fresh install', input: { modesJson: null }, output: fresh.active() });
  const summary = (modes, file) => {
    const list = modes.list();
    return {
      selected: list.selected,
      active: modes.active().id,
      modes: list.modes.map((mode) => `${mode.id}${mode.builtIn ? '' : ' (custom)'}`),
      custom: list.modes.filter((mode) => !mode.builtIn),
      file: fs.existsSync(file) ? parseOrText(fs.readFileSync(file, 'utf8')) : null,
    };
  };
  const sequence = (name, initial, steps, extra = {}) => {
    resetUuids();
    const file = path.join(tempDir('modes'), 'meeting-modes.json');
    if (initial !== null) fs.writeFileSync(file, typeof initial === 'string' ? initial : JSON.stringify(initial));
    const modes = new MeetingModes(file);
    const results = [];
    for (const [op, ...args] of [['load'], ...steps]) {
      try {
        const value = modes[op](...decode(args));
        results.push({ op, args, ok: value === undefined ? true : value, state: summary(modes, file) });
      } catch (error) {
        results.push({ op, args, error: error.message, state: summary(modes, file) });
      }
    }
    cases.push({ name, ...extra, input: { modesJson: initial, steps }, output: results });
  };
  sequence('choose built-ins, aliases and unknown ids', null, [
    ['choose', 'sales'], ['choose', 'meeting'], ['choose', 'technical'], ['choose', 'nope'], ['choose', 42], ['choose', 'General'], ['choose', 'general'],
  ]);
  sequence('saved "meeting" selection loads as team-meet', { selected: 'meeting', custom: [] }, [['active']]);
  sequence('saved "technical" selection keeps the legacy mode listed', { selected: 'technical', custom: [] }, [['active'], ['choose', 'general']]);
  sequence('unknown saved selection falls back to general', { selected: 'deleted-id', custom: [] }, [['choose', 'deleted-id']]);
  sequence('custom must be an array', { selected: 'general', custom: {} }, []);
  sequence('missing custom field', { selected: 'general' }, []);
  sequence('malformed JSON', '{oops', [], { engineDependent: true });
  sequence('JSON null', 'null', [], { engineDependent: true });
  sequence('extra saved fields are preserved by choose', { selected: 'general', custom: [], extra: 'kept?' }, [['choose', 'lecture']]);
  sequence('create, edit, references and order', null, [
    ['save', null, '  My mode  ', '  Do X.  '],
    ['save', '00000000-0000-4000-8000-000000000001', 'Renamed', 'Y', ['a', 'a', 'b']],
    ['save', '00000000-0000-4000-8000-000000000001', 'Renamed again', 'Z'],
    ['save', '00000000-0000-4000-8000-000000000001', 'All documents', 'Z', null],
    ['save', null, 'Second', '', []],
    ['save', '00000000-0000-4000-8000-000000000001', 'Edited first moves to the end', 'Z'],
    ['choose', 'general'],
    ['choose', '00000000-0000-4000-8000-000000000002'],
  ]);
  sequence('save error paths', null, [
    ['save', 'general', 'Copy', 'x'],
    ['save', UNDEFINED, 'T', 'x'],
    ['save', 'unknown-id', 'T', 'x', 'not-an-array'],
    ['save', null, '', 'x'],
    ['save', null, '   ', 'x'],
    ['save', null, 'x'.repeat(61), 'x'],
    ['save', null, 'x'.repeat(60), 'x'],
    ['save', null, 'T', 'x'.repeat(8001)],
    ['save', null, 'T', 5],
    ['save', null, 5, 'x'],
    ['save', null, 'T', 'x', 'a'],
    ['save', null, 'T', 'x', ['']],
    ['save', null, 'T', 'x', ['x'.repeat(101)]],
    ['save', null, 'T', 'x', ['x'.repeat(100)]],
    ['save', null, 'T', 'x', [1]],
    ['save', null, 'T', 'x', {}],
    ['save', null, 'T', 'x', Array.from({ length: 1001 }, (_, i) => `r${i}`)],
    ['save', null, 'T', 'x', Array.from({ length: 1000 }, (_, i) => `r${i % 3}`)],
  ]);
  sequence('remove', null, [
    ['save', null, 'One', 'a'],
    ['save', null, 'Two', 'b'],
    ['remove', '00000000-0000-4000-8000-000000000001'],
    ['remove', '00000000-0000-4000-8000-000000000002'],
    ['remove', 'general'],
    ['remove', 'missing'],
  ]);
  sequence('reload keeps custom modes and selection', { selected: 'c1', custom: [{ id: 'c1', title: 'Saved', instructions: 'Keep', referenceIds: ['r'] }] }, [
    ['choose', 'c1'],
    ['save', 'c1', 'Saved', 'Keep', UNDEFINED],
    ['remove', 'c1'],
  ]);
  writeFixture('meeting_modes.json', cases, {
    note: 'Sequence cases: output[i] is the result of input.steps[i-1] (output[0] is load()). Ids from save() come from a counter reset per case: 00000000-0000-4000-8000-<n in hex> (1, 2, ...); the original uses crypto.randomUUID(). state.file is the JSON written by writePrivateJson (null when absent).',
  });
}

// ---------------------------------------------------------------- history.json
function recordHistory() {
  const { MeetingHistory } = require(dist('meeting-history.js'));
  const cases = [];
  const ID = (n) => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`;
  const meetings = [
    { id: ID(1), title: 'System review', startedAt: 10_000, endedAt: 70_000, transcript: 'Discussed the deployment delay.', notes: 'Ana owns the rollback plan.' },
    { id: ID(2), title: 'Pricing sync', startedAt: 20_000, endedAt: 80_000, transcript: 'Discussed pricing.\nBo: 500 dollars.', notes: '' },
    { id: ID(3), title: 'Réunion ÉCOLE', startedAt: 1_700_000_000_000, endedAt: 1_700_000_360_000, transcript: 'Parlons de l\'école.', notes: '## Décisions\n- Rien' },
    { id: ID(4), title: 'Weekly', startedAt: 5_000, endedAt: 6_000, transcript: '', notes: 'TODO: ship' },
  ];
  const historyDir = tempDir('history');
  for (const meeting of meetings) fs.writeFileSync(path.join(historyDir, `${meeting.id}.json`), JSON.stringify(meeting));
  const extras = {
    [`${ID(9)}.json`]: 'malformed',
    'notes.json': JSON.stringify({ id: 'notes', title: 'Not a meeting' }),
    [`${ID(10).toUpperCase().replace('0000-4000', 'ABCD-4000')}.json`]: JSON.stringify({ ...meetings[0], id: 'upper', title: 'Upper-case file name' }),
    [`${ID(11)}.json`]: JSON.stringify({ ...meetings[1], id: 'id-from-contents', title: 'Content id differs from file name', startedAt: 30_000 }),
    [`${ID(12)}.txt`]: JSON.stringify(meetings[0]),
  };
  for (const [file, content] of Object.entries(extras)) fs.writeFileSync(path.join(historyDir, file), content);
  fs.mkdirSync(path.join(historyDir, `${ID(13)}.json`));
  const history = new MeetingHistory(historyDir);
  const directory = { meetings, extraFiles: extras, directories: [`${ID(13)}.json`] };
  for (const query of ['', '   ', 'pricing', 'PRICING', 'ROLLBACK deployment', 'ana', 'discussed', 'nomatch', 'école', 'ÉCOLE', 'reunion', 'review\n\tsystem', '500', 'todo ship', 'decisions', 'différent', 'id-from-contents', 'Content id']) {
    cases.push(caseOf(`list(${JSON.stringify(query)})`, { directory: 'fixed', query }, () => history.list(query), { fn: 'list' }));
  }
  cases.push(caseOf('list() with no argument', { directory: 'fixed', query: UNDEFINED }, () => history.list(), { fn: 'list' }));
  cases.push(caseOf('list() of a missing directory', { directory: 'missing', query: '' }, () => new MeetingHistory(path.join(historyDir, 'nope')).list(''), { fn: 'list' }));
  for (const meeting of meetings) cases.push(caseOf(`markdown(${meeting.title})`, { directory: 'fixed', id: meeting.id }, () => history.markdown(meeting.id), { fn: 'markdown' }));
  cases.push(caseOf('get(valid)', { directory: 'fixed', id: ID(2) }, () => history.get(ID(2)), { fn: 'get' }));
  for (const [name, id] of [['missing', ID(99)], ['upper-case', ID(1).toUpperCase().replace(/0/g, '0').replace('4000', 'A000')], ['path traversal', '../secrets'], ['number', 42], ['undefined', UNDEFINED], ['uuid with braces', `{${ID(1)}}`], ['uuid with suffix', `${ID(1)}.json`]]) {
    cases.push(caseOf(`get(${name})`, { directory: 'fixed', id }, () => history.get(decode(id)), { fn: 'get' }));
  }
  cases.push(caseOf('get(malformed file)', { directory: 'fixed', id: ID(9) }, () => history.get(ID(9)), { fn: 'get', engineDependent: true }));
  cases.push(caseOf('get(directory named like a meeting)', { directory: 'fixed', id: ID(13) }, () => history.get(ID(13)), { fn: 'get', engineDependent: true }));

  const editDir = tempDir('history-edit');
  const edit = (name, id, title, notes) => {
    for (const meeting of meetings) fs.writeFileSync(path.join(editDir, `${meeting.id}.json`), JSON.stringify(meeting));
    const editable = new MeetingHistory(editDir);
    cases.push(caseOf(name, { directory: 'fixed', id, title, notes }, () => {
      const result = editable.edit(decode(id), decode(title), decode(notes));
      return { result, fileText: fs.readFileSync(path.join(editDir, `${result.id}.json`), 'utf8') };
    }, { fn: 'edit' }));
  };
  edit('edit trims title and notes', ID(2), '  New title  ', '  Some notes  ');
  edit('edit empty notes allowed', ID(1), 'T', '');
  edit('edit empty title', ID(1), '', 'n');
  edit('edit title 160', ID(1), 't'.repeat(160), 'n');
  edit('edit title 161', ID(1), 't'.repeat(161), 'n');
  edit('edit title number', ID(1), 5, 'n');
  edit('edit notes undefined', ID(1), 'T', UNDEFINED);
  edit('edit notes 120001', ID(1), 'T', 'n'.repeat(120_001));
  edit('edit missing meeting', ID(77), 'T', 'n');
  edit('edit invalid id', 'bad', 'T', 'n');
  edit('edit invalid title on missing meeting reports missing first', ID(77), '', 'n');

  for (const [name, id] of [['delete existing', ID(1)], ['delete missing is silent', ID(55)], ['delete invalid id', 'x']]) {
    const deleteDir = tempDir('history-delete');
    for (const meeting of meetings) fs.writeFileSync(path.join(deleteDir, `${meeting.id}.json`), JSON.stringify(meeting));
    const store = new MeetingHistory(deleteDir);
    cases.push(caseOf(name, { directory: 'fixed', id }, () => { store.delete(id); return { remaining: store.list().map((item) => item.id) }; }, { fn: 'delete' }));
  }

  const realNow = Date.now;
  for (const [name, startedAt, now, transcript] of [
    ['add trims transcript and titles with the local date', 1_700_000_000_000, 1_700_000_600_000, '  Hello team.  \n'],
    ['add at epoch', 0, 60_000, 'x'],
  ]) {
    resetUuids();
    const addDir = tempDir('history-add');
    const store = new MeetingHistory(path.join(addDir, 'history'));
    Date.now = () => now;
    try {
      cases.push(caseOf(name, { startedAt, now, transcript }, () => {
        const meeting = store.add(startedAt, transcript);
        return { meeting, fileText: fs.readFileSync(path.join(addDir, 'history', `${meeting.id}.json`), 'utf8'), listed: store.list() };
      }, { fn: 'add', engineDependent: true }));
    } finally { Date.now = realNow; }
  }
  writeFixture('history.json', cases, {
    intl: { locale: INTL.locale, timeZone: INTL.timeZone },
    directory,
    note: 'input.directory "fixed" = stamp.directory written to one folder (meetings as <id>.json, extraFiles verbatim, directories as empty folders). add() titles depend on intl.locale/timeZone.',
  });
}

// ---------------------------------------------------------------- auto_answer.json
function recordAutoAnswer() {
  const { isAcknowledgment, isInterviewPrompt } = require(dist('auto-answer.js'));
  const texts = [
    '', '   ', 'Mm-hmm', 'mmhmm', 'Mhm', 'uh huh', 'Uh-huh.', 'Uhhuh?', 'hmm', 'Hm', 'Oh', 'Ooh?', 'ohh', 'Ah', 'aham', 'Right?', 'All right.', 'alright', 'Great', 'great.',
    'Good', 'Okay', 'OK!', 'ok', 'Yeah, yeah.', 'yep', 'Yes', 'Sure', 'Exactly', 'Got it.', 'I see', 'Makes sense', 'Go on', 'Please continue', 'Certo?', 'Entendi, certo?', 'Sim',
    'Ótimo', 'ótimo!', 'ÓTIMO', 'Legal', 'beleza', 'Mm-hmm; Right?; Great; Ooh?', 'Mm-hmm. Great. Right?', 'Great, thanks', 'Great, how would you scale that?', 'Rightly', 'Oklahoma',
    'Simple', 'legalize', 'm', 'mmm', 'Yesterday', 'goodness', 'Right… okay — sure', 'Right\u00a0okay', 'right\u2028ok', 'certoé', 'oké', 'ok_', 'ok1', 'Uh huh?', 'surely',
    'Walk me through a production incident.', 'Walk us through it', 'Como você testaria isso?', 'como você testaria isso', 'Why this database', 'Why?', 'why', 'Right join or left join?',
    'Thanks for joining.', 'How would you handle it if', 'How would you handle it if?', 'Tell me about the…', 'Tell me about the...', 'Tell me about yourself', 'tell us why', 'What', 'What is',
    'So. What is next', 'Nice! Describe your last project', 'Explain CAP', 'Design a URL shortener. How would you scale redirects?', 'Implement a queue', 'Can you', 'Can you hear me', 'could you elaborate',
    'Would you use Kafka?', 'Which one and', 'Which one and?', 'Do you like it?', 'Do you like it', 'Quais os riscos', 'Por que isso', 'por que', 'Conte sobre você', 'Descreva o sistema', 'Explique porque',
    'Is it fast？', 'Is it fast？  ', '「なぜ？」', 'Somehow it works', 'showcase this', 'I know how it works', 'OK. how it works', 'Really?how', 'Because', 'the', 'with?', 'when', 'se', 'que.', 'nose',
    'What happens if that cache goes down?', 'We shipped it..', 'What about it..', 'Hmm, what do you think', 'Mm-hmm. Great. Right?\nWhat about caching?', 'Describe', 'describe\tit', 'explainthis', 'HOW DO YOU TEST',
    'What İs this', 'ſure', 'K', 'ok\u0130', 'Great\ufeffGreat', 'Great\u0085Great', 'what\u0085x', 'what\u00a0x', '. what x', '.what x', '! ? why x',
  ];
  const cases = [];
  for (const text of [...new Set(texts)]) {
    cases.push(caseOf(`isAcknowledgment(${JSON.stringify(text)})`, { text }, () => isAcknowledgment(text), { fn: 'isAcknowledgment' }));
    cases.push(caseOf(`isInterviewPrompt(${JSON.stringify(text)})`, { text }, () => isInterviewPrompt(text), { fn: 'isInterviewPrompt' }));
  }
  writeFixture('auto_answer.json', cases);
}

// ---------------------------------------------------------------- main
(async () => {
  recordAutoAnswer();
  recordNormalizeShortcut();
  recordValidateSettings();
  recordSettingsTables();
  recordSettingsStore();
  await recordAgentConfig();
  await recordTranscriptionConfig();
  recordConstrainOverlay();
  recordBoundedText();
  recordWav();
  await recordAgentRequests();
  await recordOpenAiAdapter();
  await recordCloudStt();
  recordMeetingModes();
  recordHistory();
  for (const [file, count] of written) console.log(`${file.padEnd(28)} ${String(count).padStart(4)} cases`);
})().catch((error) => {
  console.error(error);
  process.exit(1);
});
