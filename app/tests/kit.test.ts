// The polish kit (Next/docs/reports/R4-KIT.md): every accent's colours in app.css match tools/accents.mjs and hold
// 4.5:1 for text, every new colour pair does, and the shared pieces' rules (state labels, the meter, project tiles,
// agents' marks, bots) behave.
import { describe, expect, it, vi } from 'vitest';
import fs from 'node:fs';
import { ACCENT_SETS, cr } from '../tools/accents.mjs';
import { ACCENTS, ACCENT_COLOUR } from '../src/lib/accent';

const css = fs.readFileSync(new URL('../src/app.css', import.meta.url), 'utf8');
const theme = (name: string) => css.match(new RegExp(`--color-${name}: (#[0-9a-f]{6})`))?.[1];
const block = (a: string) => {
  const b = css.match(new RegExp(`:root\\[data-accent='${a}'\\] \\{([\\s\\S]*?)\\}`))?.[1] ?? '';
  return Object.fromEntries([...b.matchAll(/--color-([a-z0-9-]+): (#[0-9a-f]{6})/g)].map((m) => [m[1], m[2]]));
};
const KEYS: Record<string, string> = { side: 'side', s1: 's1', s2: 's2', hov: 'hov', rule: 'rule', line: 'line', ctl: 'ctl', m1: 'm1', m2: 'm2', ground2: 'ground-side', acc: 'acc', accHov: 'acc-hov', ring: 'acc-ring', pale: 'acc-pale', tx: 'acc-tx' };
type Set = Record<string, string>;
const sets = ACCENT_SETS as Record<string, Set>;

describe('the accent and its greys', () => {
  it('app.css holds what tools/accents.mjs works out, teal in @theme and the others under data-accent', () => {
    for (const a of ACCENTS) {
      const got = a === 'teal' ? null : block(a);
      for (const [k, tok] of Object.entries(KEYS)) {
        // Round 14 (Warm paper): an accent's block holds only its own colours; its greys are @theme's.
        const v = a === 'teal' ? theme(tok) : (got![tok] ?? theme(tok));
        expect(v, `${a} ${tok}`).toBe(sets[a][k]);
      }
      expect(sets[a].acc).toBe(ACCENT_COLOUR[a]);
      // Round 26 (lane look, item 35): the chosen row is the accent's pale tint in every accent.
      expect(sets[a].sel, `${a} sel`).toBe(sets[a].pale);
    }
    expect(css).toMatch(/--color-sel: var\(--color-acc-pale\);/);
  });
  it('the greys are the same warm paper in every accent (round 14), and no accent block sets one', () => {
    for (const a of ACCENTS) {
      for (const k of ['side', 's1', 's2', 'hov', 'rule', 'line', 'ctl', 'm1', 'm2', 'ground2']) expect(sets[a][k], `${a} ${k}`).toBe(sets.teal[k]);
      if (a !== 'teal') for (const tok of Object.keys(block(a))) expect(tok, `${a} sets ${tok}`).toMatch(/^acc/);
    }
  });
  it('every text pair of every accent holds 4.5:1', () => {
    for (const a of ACCENTS) {
      const s = sets[a];
      for (const t of ['m1', 'm2']) for (const g of ['#ffffff', theme('g')!, s.side, s.ground2, s.s1, s.s2, s.hov, s.sel]) expect(cr(s[t], g), `${a} ${t} on ${g}`).toBeGreaterThanOrEqual(4.5);
      for (const g of [s.acc, s.accHov]) expect(cr('#ffffff', g), `${a} white on ${g}`).toBeGreaterThanOrEqual(4.5);
      for (const g of ['#ffffff', theme('g')!, s.pale, s.ring]) expect(cr(s.tx, g), `${a} accent text on ${g}`).toBeGreaterThanOrEqual(4.5);
    }
  });
});

describe('the new colour pairs', () => {
  const t = (n: string) => theme(n)!;
  const pairs: [string, string][] = [
    [t('ask'), t('askbg')], [t('ask'), '#ffffff'], [t('amber'), t('amberbg')], [t('green'), t('greenbg')], [t('red'), t('redbg')], [t('m1'), t('s2')],
    [t('amberlab'), t('amberbg')], [t('needtx'), t('needbg')], [t('chgtx'), t('chgbg')], [t('bot'), t('botbg')],
    [t('lv-plan'), t('askbg')], [t('lv-edit'), t('amberbg')], [t('lv-auto'), t('greenbg')], [t('lv-full'), t('redbg')],
    ['#ffffff', t('ask')], ['#ffffff', t('amber')], ['#ffffff', t('green')], ['#ffffff', t('red')],
    [t('saystx'), t('saysbg')], [t('edited'), '#ffffff'],
    ...['syn-kw', 'syn-str', 'syn-num', 'syn-call', 'syn-type', 'm2'].flatMap((k) => [t(k), t(k), t(k)].map((c, i) => [c, ['#ffffff', t('dadd'), t('ddel')][i]] as [string, string])),
  ];
  it.each(pairs)('%s on %s holds 4.5:1', (a, b) => expect(cr(a, b)).toBeGreaterThanOrEqual(4.5));
  // Round 29 (124): the no-project tile is pale with a muted mark, a mark (not words) held to 3:1.
  it('the no-project mark holds 3:1 on its tile', () => expect(cr(t('noproj-mark'), t('noproj'))).toBeGreaterThanOrEqual(3));
});

import { STATE_TONE, STATE_WORDS, diffSquares, meterTone, rowLabel } from '../src/lib/words';
import { agentMarkFile, firstLetter, onWhite, tileColour } from '../src/lib/faces';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { flushSync } from 'svelte';

describe('state labels (polish 1)', () => {
  it('say the same words for each state, in their tone', () => {
    expect(rowLabel('request', { tool: 'run', detail: 'npm test' })).toEqual({ kind: 'request', tone: 'amber', word: 'Asks to run', rest: 'npm test', mono: true });
    expect(rowLabel('request', { tool: 'edit', detail: 'a.rs' })?.word).toBe('Asks to edit');
    expect(rowLabel('request', {})).toMatchObject({ kind: 'waiting', tone: 'amber', rest: '' });
    expect(rowLabel('question', { detail: 'Which one?' })).toMatchObject({ word: 'Asks you', tone: 'blue', rest: 'Which one?' });
    expect(rowLabel('review', { files: 14 })).toMatchObject({ word: 'Ready for review', tone: 'green', rest: '14 files' });
    expect(rowLabel('failure', { detail: 'exit 1' })).toMatchObject({ word: 'Failed', tone: 'red' });
    expect(rowLabel('working', { detail: 'cargo test' })).toMatchObject({ word: 'Running', mono: true, tone: 'work' });
    expect(rowLabel('working', { elapsed: '4m 00s' })).toMatchObject({ word: 'Working', rest: '4m 00s' });
    expect(rowLabel('finished', { detail: 'Done it.' })).toMatchObject({ word: 'Replied', rest: 'Done it.' });
    expect(rowLabel('none', {})).toBeNull();
    // A thread marked done reads as done, not as what it last asked.
    expect(rowLabel('request', { tool: 'run', detail: 'npm test', done: true })).toMatchObject({ kind: 'done', word: 'Done', tone: 'grey', rest: '' });
    expect(rowLabel('question', { detail: 'Which one?', done: true })).toMatchObject({ word: 'Done', rest: '' });
    expect(rowLabel('failure', { detail: 'exit 1', done: true })).toMatchObject({ word: 'Done', tone: 'grey' });
    expect(rowLabel('review', { files: 14, done: true })).toMatchObject({ word: 'Done', rest: '14 files' });
    expect(rowLabel('finished', { detail: 'All green.', done: true })).toMatchObject({ word: 'Done', rest: 'All green.' });
    expect(STATE_TONE.working).toBe('work');
    expect(STATE_TONE.stopped).toBe('grey');
    for (const k of Object.keys(STATE_WORDS)) expect(STATE_TONE[k as keyof typeof STATE_TONE]).toBeTruthy();
  });
});

describe('the meter and the squares (polish 1, 5)', () => {
  it('colours what is left', () => {
    expect([100, 50, 49, 20, 19, 0].map(meterTone)).toEqual(['ok', 'ok', 'mid', 'mid', 'low', 'low']);
  });
  it('splits five squares in the change\'s proportion, never hiding a kind it has', () => {
    expect(diffSquares(214, 36)).toBe(4);
    expect(diffSquares(10, 0)).toBe(5);
    expect(diffSquares(0, 10)).toBe(0);
    expect(diffSquares(1, 1000)).toBe(1);
    expect(diffSquares(1000, 1)).toBe(4);
    expect(diffSquares(0, 0)).toBe(0);
  });
});

describe('who has a picture (way A, 37)', () => {
  it('finds each agent\'s own mark, and none for the Demo agent or a hand-added ACP agent', () => {
    expect(agentMarkFile({ id: 'claude', name: 'Claude Code' })).toBe('/agents/claude.svg');
    expect(agentMarkFile({ id: 'codex', name: 'Codex' })).toBe('/agents/codex.svg');
    expect(agentMarkFile({ id: 'acp:opencode', name: 'OpenCode' })).toBe('/agents/opencode.svg');
    expect(agentMarkFile({ id: 'acp:my-thing', name: 'Cursor' })).toBe('/agents/cursor.svg');
    expect(agentMarkFile({ id: 'fake', name: 'Demo agent' })).toBeUndefined();
    expect(agentMarkFile({ id: 'acp:q', name: 'Q' })).toBeUndefined();
    expect(firstLetter('🦊 fox')).toBe('F');
    expect(firstLetter('')).toBe('?');
    expect(firstLetter('ñandú')).toBe('Ñ');
  });
  it('darkens a project\'s tile only as far as white needs for 4.5:1', () => {
    for (const c of ['#2f9e8f', '#c2410c', '#7c3aed', '#2563eb', '#b45309', '#be185d', '#4d7c0f', '#0e7490', '#d08a2b', '#4f7fd6', '#ffffff', '#ffd591']) expect(onWhite(tileColour(c)), c).toBeGreaterThanOrEqual(4.5);
    expect(tileColour('#7c3aed')).toBe('#7c3aed');
    expect(tileColour('not a colour')).toBe('#56606b');
  });
  it('recovers a transient project icon failure without changing the saved version', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const app = new App(e, new URLSearchParams('data=demo&still=1'));
    await app.connect();
    try {
      const p = app.project('p-relay')!;
      const spy = vi.spyOn(e, 'call').mockRejectedValueOnce(new Error('Peer connecting'));
      expect(app.projectIconUrl(p)).toBeUndefined();
      await vi.waitFor(() => expect(app.projectIconUrl(p)).toMatch(/^data:image/), { timeout: 2200 });
      expect(spy.mock.calls.filter(([m]) => m === 'project.icon')).toHaveLength(2);
    } finally { app.dispose(); }
  });
  it('tells a bot from an agent, and fetches a project\'s icon once per version', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    const app = new App(e, new URLSearchParams('data=demo&still=1'));
    await app.connect();
    expect(app.isBot('acp:lumi')).toBe(true);
    expect(app.isBot('claude')).toBe(false);
    const relay = app.project('p-relay')!;
    expect(relay.icon?.from).toBe('found');
    expect(app.projectIconUrl(relay)).toBeUndefined();
    const url = await vi.waitFor(() => {
      flushSync();
      const u = app.projectIconUrl(app.project('p-relay')!);
      if (!u) throw new Error('not yet');
      return u;
    });
    expect(url.startsWith('data:image/svg+xml;base64,')).toBe(true);
    expect(app.projectIconUrl(app.project('p-lumen')!)).toBeUndefined();
    // Back to the letter, then a picked file, then found again.
    await app.engine.call('project.iconSet', { id: 'p-relay', letter: true });
    await new Promise((r) => setTimeout(r, 0));
    expect(app.project('p-relay')!.icon).toBeUndefined();
    expect(app.project('p-relay')!.iconLetter).toBe(true);
    await expect(app.engine.call('project.iconSet', { id: 'p-relay', path: '/tmp/x.html' })).rejects.toThrow();
    const r = await app.engine.call('project.iconSet', { id: 'p-relay', path: '/tmp/logo.png' });
    expect(r.project.icon).toMatchObject({ from: 'picked', name: 'logo.png' });
    // The picked one is shown, then the found one again: asked for again though it was shown before.
    await vi.waitFor(() => {
      flushSync();
      if (!app.projectIconUrl(app.project('p-relay')!)) throw new Error('not yet');
    });
    await app.engine.call('project.iconSet', { id: 'p-relay' });
    await new Promise((r) => setTimeout(r, 0));
    expect(app.project('p-relay')!.icon?.v).toBe('r1');
    await vi.waitFor(() => {
      flushSync();
      if (!app.projectIconUrl(app.project('p-relay')!)) throw new Error('not asked for again');
    });
  });
});
