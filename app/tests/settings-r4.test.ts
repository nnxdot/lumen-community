// Round 4, lane E (docs/reports/R4-SETTINGS.md): the theme kept by the device (Light, Dark or Match the system), what
// is left of an agent's limit (22, 33), and Search settings' words: every row it names is a row Settings shows.
import { WRA } from '../src/lib/screens/settings/words-r23s-alerts';
import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { THEMES, THEMES_BUILT, isTheme, setTheme, themeNow } from '../src/lib/theme';
import { leftOf } from '../src/lib/screens/settings/left';
import { FIND, WS } from '../src/lib/words-settings';
import { WSH } from '../src/lib/screens/settings/words-r23s-shell';
import { WI } from '../src/lib/words-inbox';
import { WV as WPV } from '../src/lib/words-preview';
import { WV } from '../src/lib/voice/words-voice';
import { WGL } from '../src/lib/screens/git/words-ghlinks';
import { WW } from '../src/lib/media/web-pictures.svelte';
import { WN } from '../src/lib/words-notify';
import { W9 } from '../src/lib/screens/settings/words-r9';
import { WE } from '../src/lib/screens/settings/words-effects-settings';
import { meterTone } from '../src/lib/words';
import { cr as contrast } from '../tools/accents.mjs';

const store = new Map<string, string>();
(globalThis as unknown as { localStorage: Storage }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
  clear: () => store.clear(),
  key: () => null,
  length: 0,
} as Storage;
afterEach(() => store.clear());

describe('the theme', () => {
  it('offers Light, Dark and Match the system, all three choosable since the dark theme (26)', () => {
    expect([...THEMES]).toEqual(['light', 'dark', 'system']);
    expect([...THEMES_BUILT]).toEqual(['light', 'dark', 'system']);
    expect(themeNow()).toBe('light');
    expect(setTheme('dark')).toBe('dark');
    expect(store.get('lumen.theme')).toBe('dark');
    expect(setTheme('system')).toBe('system');
    expect(themeNow()).toBe('system');
    expect(setTheme('light')).toBe('light');
    expect(store.has('lumen.theme')).toBe(false);
    expect(isTheme('sepia')).toBe(false);
  });
  it('reads a kept theme it does not know as Light', () => {
    store.set('lumen.theme', 'dark');
    expect(themeNow()).toBe('dark');
    store.set('lumen.theme', 'nonsense');
    expect(themeNow()).toBe('light');
  });
});

describe('what is left of a limit', () => {
  const usage = [
    { agentId: 'claude', readable: true, windows: [{ name: '5h' as const, usedPct: 38 }] },
    { agentId: 'codex', readable: true, windows: [{ name: '5h' as const, usedPct: 100.4 }] },
    { agentId: 'cursor', readable: false, windows: [] },
    { agentId: 'muse', readable: true, windows: [] },
  ];
  it('is the first window left, rounded and held to 0 to 100', () => {
    expect(leftOf(usage, 'claude')).toBe(62);
    expect(leftOf(usage, 'codex')).toBe(0);
  });
  it('is nothing where the limit was never read, has no window, or the agent sends no usage', () => {
    expect(leftOf(usage, 'cursor')).toBeNull();
    expect(leftOf(usage, 'muse')).toBeNull();
    expect(leftOf(usage, 'opencode')).toBeNull();
    expect(leftOf([], 'claude')).toBeNull();
  });
  it('reads in the meter colours and its words', () => {
    expect(meterTone(62)).toBe('ok');
    expect(meterTone(34)).toBe('mid');
    expect(meterTone(5)).toBe('low');
    expect(WS.left(62)).toBe('62% left');
  });
});

describe('Search settings', () => {
  const src = (f: string) => readFileSync(new URL(`../src/lib/screens/settings/${f}`, import.meta.url), 'utf8');
  it('names a row for every section, and a line under each section', () => {
    // Round 23 (lane shell): General is Threads and Appearance.
    for (const s of ['threads', 'conversations', 'voice', 'profile', 'appearance', 'agents', 'projects', 'devices', 'notifications', 'keys', 'about']) {
      expect(FIND[s]?.length, s).toBeGreaterThan(0);
      expect(WS.lines[s], s).toBeTruthy();
    }
  });
  it("names Notifications' rows by the headings that part shows", () => {
    // Round 23 settings (lane alerts): the pane's own headings now.
    const shown = [WRA.tellHead, WRA.plan, WRA.quietRow, WRA.pause, WRA.phonesHead, WN.closeHead, WN.loginHead, 'Sounds'];
    expect(src('../../notify/SoundSettings.svelte')).toContain('>Sounds</h4>');
    for (const [label] of FIND.notifications) expect(shown, label).toContain(label);
  });
  it("names Inbox, Conversations and Voice rows by their visible labels", () => {
    // Round 23 (lane shell): each row's label is what the pane, or the row it holds, draws.
    const shown = ['Threads.svelte', 'ThreadFields.svelte', 'ReadyOpensRow.svelte', 'SpentRow.svelte', 'WebPicturesRow.svelte', '../ArchiveSetting.svelte', '../../preview/LinksRow.svelte', '../git/GhLinksRow.svelte', '../../voice/VoiceSettings.svelte', '../../voice/DictionarySettings.svelte', '../../voice/DictationSettings.svelte', 'UtilityModel.svelte'].map(src).join('\n');
    const keys: Record<string, string[]> = {
      [WSH.startsWith]: ['{WSH.startsWith}'],
      'Utility model': ['>Utility model</h4>'],
      Access: ['>Access</h4>'],
      Composer: ['>Composer</h4>'],
      'Reading & privacy': ['Reading &amp; privacy'],
      Dictionary: ['{WD.head}'],
      'On-device speech': ['>On-device speech</h4>'],
      [WS.agent]: ['label={WS.agent}'],
      [WS.model]: ['ModelMenu'],
      [WS.effort]: ['label={WS.effort}', 'defaultEfforts'],
      'Main thread': ['label="Main thread"'],
      Subagents: ['label="Subagents"'],
      [WSH.worksIn]: ['WSH.worksIn'],
      [WI.nameThreads]: ['WI.nameThreads'],
      [WSH.readyLabel]: ['WSH.readyLabel'],
      'Mark inactive threads done': ['label="Mark inactive threads done"'],
      'Mark done when a pull request merges': ['Mark done when a pull request merges'],
      'Show in thread header': ['Show in thread header'],
      'Undo send': ['Undo send'],
      'Suggest a follow-up': ['Suggest a follow-up'],
      'AI follow-up suggestions': ['aiLabel'],
      'Live Markdown preview': ['Live Markdown preview'],
      [WSH.archiveLabel]: ['WSH.archiveLabel'],
      [WSH.spentTitle]: ['WSH.spentTitle'],
      [WPV.openInLumen]: ['WV.openInLumen'],
      [WGL.label]: ['WGL.label'],
      [WW.row]: ['WW.row'],
      [W9.hide]: ['W9.hide'],
      [WV.dictationCalls]: ['WV.dictationCalls'],
      [WV.readReplies]: ['WV.readReplies'],
      [WSH.voiceRow]: ['data-find={WSH.voiceRow}'],
      // Round 28 (lane small, Sam's 104): Lists → Your list.
      Language: ['label="Language"'],
    };
    for (const [label] of [...FIND.threads, ...FIND.conversations, ...FIND.voice]) {
      expect(keys[label], label).toBeTruthy();
      for (const k of keys[label]) expect(shown, label).toContain(k);
    }
  });
});

describe('the section tiles', () => {
  it('hold their white icons at 3:1 or more', () => {
    // Round 23 (lane themes): the tiles are tokens in styles/dark.css, light and dark.
    const css = readFileSync(new URL('../src/lib/styles/dark.css', import.meta.url), 'utf8');
    const tiles = [...css.matchAll(/--color-tile-[a-z]+:\s*(#[0-9a-f]{6})/g)].map((m) => m[1]);
    expect(tiles.length).toBe(16); // seven sections and the Account (ACCOUNT.md), in light and in dark
    for (const t of tiles) expect(contrast('#ffffff', t), t).toBeGreaterThanOrEqual(3);
  });
});
