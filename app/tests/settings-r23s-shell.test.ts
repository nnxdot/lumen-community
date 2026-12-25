// Round 23 settings, lane shell (docs/reports/R23S-SHELL.md): the list in four groups with each pane's gate, old
// 'general' links opening Threads, Settings search with the pane and section of each result and the typed words
// marked (polish 23), and no colour of their own in what the lane added (THEMES.md).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { findSettings, marks, whereOf, type FindEntry } from '../src/lib/screens/settings/settings-find';
import { settingsGroups, shownPane, PANE_ICON } from '../src/lib/screens/settings/settings-groups';
import { FIND, WS } from '../src/lib/words-settings';
import { WSH } from '../src/lib/screens/settings/words-r23s-shell';

const all = () => true;
const none = () => false;

describe('the list in four groups', () => {
  it('holds every pane in the drawing’s order, under its group', () => {
    const g = settingsGroups(all, true);
    expect(g.map((x) => x.id)).toEqual(['work', 'here', 'alerts', 'help']);
    expect(g.map((x) => x.panes)).toEqual([
      ['threads', 'conversations', 'voice', 'agents', 'tools', 'skills', 'projects'],
      ['appearance', 'devices', 'cloud', 'account', 'profile', 'addons'],
      ['notifications', 'spending'],
      ['keys', 'health', 'import', 'about'],
    ]);
    for (const x of g) expect(WSH.groups[x.id]).toBeTruthy();
  });
  it('keeps each pane’s feature gate, and Keys a computer’s only', () => {
    const g = settingsGroups(none, false).flatMap((x) => x.panes);
    expect(g).toEqual(['threads', 'conversations', 'voice', 'agents', 'projects', 'appearance', 'devices', 'notifications', 'about']);
    expect(settingsGroups(none, true).flatMap((x) => x.panes)).toContain('keys');
    expect(settingsGroups((f) => f === 'mcp-servers', false).flatMap((x) => x.panes)).toContain('tools');
    expect(settingsGroups((f) => f === 'spend', false).flatMap((x) => x.panes)).toContain('spending');
  });
  it('names and draws every pane', () => {
    for (const p of settingsGroups(all, true).flatMap((x) => x.panes)) {
      expect(PANE_ICON[p], p).toBeTruthy();
      if (!['health', 'import', 'addons'].includes(p)) {
        // those three add their names when Settings loads (health-tab.ts, import-tab.ts, addons-tab.ts)
        expect(WS.tabs[p], p).toBeTruthy();
        expect(WS.lines[p], p).toBeTruthy();
      }
    }
  });
  it("opens Threads for an old 'general', Projects for a project's memory", () => {
    const panes = settingsGroups(all, true).flatMap((x) => x.panes);
    expect(shownPane('general', panes)).toBe('threads');
    expect(shownPane(null, panes)).toBe('threads');
    expect(shownPane('memory', panes)).toBe('projects');
    expect(shownPane('spending', panes)).toBe('spending');
    expect(shownPane('cloud', settingsGroups(none, true).flatMap((x) => x.panes))).toBe('threads');
    expect(WS.tabs.general).toBe('Inbox');
  });
});

describe('Settings search', () => {
  const rows: Record<string, FindEntry[]> = {
    notifications: [
      ['Quiet hours', 'do not disturb from to', 'Quiet'],
      ['Pause all notifications', 'pause notices', 'Quiet'],
      ['Tell me when', 'requests questions'],
    ],
    appearance: [['Strength', 'background quiet clear', 'Background']],
    threads: [[WS.agent, 'agent default', WSH.startsWith]],
  };
  const names: Record<string, string> = { notifications: 'Notifications', appearance: 'Appearance', threads: 'Threads' };
  const find = (q: string) => findSettings(q, ['threads', 'appearance', 'notifications'], (s) => rows[s] ?? [], (s) => names[s], () => '');

  it('finds nothing for no words', () => {
    expect(find('  ')).toBeNull();
  });
  it('gives each result its pane and section, panes in the list’s order', () => {
    const h = find('quiet')!;
    expect(h.map((x) => x.label)).toEqual(['Strength', 'Quiet hours', 'Pause all notifications']);
    expect(whereOf(h[1], (s) => names[s])).toBe('Notifications › Quiet');
    expect(whereOf(h[0], (s) => names[s])).toBe('Appearance › Background');
  });
  it('needs every word, in the label, its words or its section', () => {
    expect(find('pause quiet')!.map((x) => x.label)).toEqual(['Pause all notifications']);
    expect(find('quiet tell')).toEqual([]);
  });
  it('matches a typed word at the start of a word only', () => {
    rows.appearance.push(['Code size', 'code size font monospace', 'Text']);
    expect(find('pace')).toEqual([]);
    expect(find('mono')!.map((x) => x.label)).toEqual(['Code size']);
    rows.appearance.pop();
    expect(marks('Do not disturb', 'turb')).toEqual([{ t: 'Do not disturb', m: false }]);
  });
  it('lists a pane by its own name', () => {
    expect(find('notif')![0]).toEqual({ section: 'notifications', label: null });
  });
  it('marks the typed words, each place they are', () => {
    expect(marks('Quiet hours', 'quiet')).toEqual([
      { t: 'Quiet', m: true },
      { t: ' hours', m: false },
    ]);
    expect(marks('Notifications › Quiet', 'qui not')).toEqual([
      { t: 'Not', m: true },
      { t: 'ifications › ', m: false },
      { t: 'Qui', m: true },
      { t: 'et', m: false },
    ]);
    expect(marks('Text', '')).toEqual([{ t: 'Text', m: false }]);
  });
  it('takes a lane’s entries with a section as they are', () => {
    const before = FIND.notifications.length;
    FIND.notifications.push(['Quiet weekends', 'weekend saturday sunday', 'Quiet']);
    const h = findSettings('weekend', ['notifications'], (s) => FIND[s], (s) => WS.tabs[s], (s) => WS.lines[s])!;
    expect(h).toEqual([{ section: 'notifications', label: 'Quiet weekends', place: 'Quiet' }]);
    FIND.notifications.length = before;
  });
  it("finds conversation and voice settings under their sections", () => {
    const h = findSettings('worktree', ['conversations'], (s) => FIND[s], (s) => WS.tabs[s], (s) => WS.lines[s])!;
    expect(h[0]).toEqual({ section: 'conversations', label: WSH.worksIn, place: WSH.startsWith });
    const v = findSettings('pace', ['voice'], (s) => FIND[s], (s) => WS.tabs[s], (s) => WS.lines[s])!;
    expect(v.map((x) => x.place)).toContain(WSH.voice);
  });
});

// Sam (2026-12-03): themes cover every new screen. What this lane added or changed carries no colour of its own.
const ROOT = path.join(__dirname, '../src/lib');
const FILES = [
  'screens/settings/Threads.svelte',
  'screens/settings/ProfilePane.svelte',
  'screens/settings/settings-search.ts',
  'screens/settings/threads-r23.css',
  'screens/settings/thread-prefs.css',
  'screens/settings/ThreadFields.svelte',
  'screens/settings/PickRow.svelte',
  'screens/compose/CompactMenu.svelte',
  'screens/compose/ContextControls.svelte',
  'screens/steps/ImageRead.svelte',
  'screens/StartLine.svelte',
  'screens/compose/WorkLine.svelte',
  'screens/AgentMsg.svelte',
  'screens/Steps.svelte',
  'screens/settings/SettingsDialog.svelte',
  'screens/settings/Spending.svelte',
  'screens/settings/Parts.svelte',
  'screens/settings/Settings.svelte',
  'screens/settings/r14-settings.css',
  'screens/settings/settings-find.ts',
  'screens/settings/settings-groups.ts',
  'screens/settings/ReadyOpensRow.svelte',
  'screens/settings/SpentRow.svelte',
  'screens/ArchiveSetting.svelte',
  'preview/LinksRow.svelte',
  'phone/PSettings.svelte',
  'phone/psettings-r23.css',
  'voice/VoiceSettings.svelte',
  'voice/voice-settings-r23.css',
];
const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
const LITERALS = [/#[0-9a-fA-F]{3,8}\b(?![\w-])/, /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/, new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i')];
const strip = (s: string) => s.replace(/var\(--color-[\w-]+\)/g, 'themeToken').replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/(^|[^:])\/\/.*$/gm, '$1');
describe('no colour literal in what the shell lane added', () => {
  for (const f of FILES)
    it(f, () => {
      const lines = strip(fs.readFileSync(path.join(ROOT, f), 'utf8')).split('\n');
      expect(lines.map((l, i) => [i + 1, l] as const).filter(([, l]) => LITERALS.some((r) => r.test(l))).map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
});
