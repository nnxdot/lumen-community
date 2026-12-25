// Round 23, lane livecards (docs/LIVE.md): the phone's "Live cards" setting in Settings, Notifications, and the
// protocol's live shapes. And, as every lane (Sam: themes cover every new screen), the files this lane added or changed
// carry no colour of their own: only the theme's tokens (docs/THEMES.md).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { BrowserShell } from '../src/lib/shell/browser';
import { LiveSet, PUSH_EVENTS, PushMessage } from '../src/lib/protocol/schema-push';
import { check } from '../src/lib/protocol/schema';
import { WLC } from '../src/lib/words-live';

const ROOT = path.join(__dirname, '../src/lib');
const FILES = ['push/LiveCards.svelte', 'push/push.css', 'words-live.ts', 'shell/types.ts', 'shell/browser.ts', 'protocol/schema-push.ts', 'screens/settings/Notifications.svelte'];
const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
const LITERALS = [
  /#[0-9a-fA-F]{3,8}\b(?![\w-])/,
  /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
  new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i'),
];
const strip = (s: string) => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/(^|[^:])\/\/.*$/gm, '$1');

describe('no colour literal in the files live cards touched', () => {
  for (const f of FILES)
    it(f, () => {
      const lines = strip(fs.readFileSync(path.join(ROOT, f), 'utf8')).split('\n');
      const bad = lines.map((l, i) => [i + 1, l] as const).filter(([, l]) => LITERALS.some((r) => r.test(l)));
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
});

describe('live cards on a phone', () => {
  it('is on by default, showing the project and the time on a locked screen, and keeps her choice', async () => {
    const sh = new BrowserShell(new URLSearchParams('shell=client'));
    expect(await sh.liveCards()).toEqual({ on: true, lock: 'project' });
    expect(await sh.setLiveCards({ on: true, lock: 'none' })).toEqual({ on: true, lock: 'none' });
    expect(await sh.setLiveCards({ on: false, lock: 'none' })).toEqual({ on: false, lock: 'none' });
    expect(sh.calls.filter((c) => c.method === 'setLiveCards').map((c) => c.arg)).toEqual(['true:none', 'false:none']);
  });
  it('is not on a computer', async () => {
    expect(await new BrowserShell(new URLSearchParams('')).liveCards()).toBeNull();
  });
  it('says each choice in words', () => {
    for (const l of ['all', 'project', 'none'] as const) {
      expect(WLC.lockNames[l].length).toBeGreaterThan(0);
      expect(WLC.lockDoes[l].endsWith('.')).toBe(true);
    }
    expect(WLC.lockDoes.project).toMatch(/No thread's title/);
  });
  it('reads the live set, its event and its push strictly', () => {
    const set = {
      machineId: 'm-1',
      machine: 'Mac mini',
      at: 5,
      threads: [{ threadId: 't-1', title: 'Fix', agentId: 'claude', agent: 'Claude Code', state: 'working', startedAt: 1, step: { kind: 'edit', what: 'a.kt' }, planDone: 1, planOf: 3 }],
    };
    expect(check(LiveSet, set, true)).toEqual([]);
    expect(check(PUSH_EVENTS.live!, { live: set }, true)).toEqual([]);
    expect(check(PushMessage, { t: 'live', live: set, sent: 5 }, true)).toEqual([]);
    expect(check(LiveSet, { ...set, threads: [{ ...set.threads[0], state: 'later' }] }, true).length).toBeGreaterThan(0);
  });
});
