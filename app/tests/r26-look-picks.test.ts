// Round 26, lane look, items 51 and 52 (docs/reports/R26-LOOK.md).
// 51. Sam: "theres a bug where sometimes phosphor-esque themes wont let me pick them idk why its on desktop". A pick
//     always ends in the look on the page or a line saying why not: the queue of changes is never left broken by one
//     that threw, and a pick forgets the theme's earlier refusals (two in a row held it as "failed" for good).
// 52. Sam: "remove 'back to next's look' from the appearance section we literally have the next theme to select there".
//     The key is gone from Appearance; picking Next does all it did; the floating key and the command stay.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import phosphor from '../src/lib/theme/builtin/phosphor.json';
import type { Theme, ThemeKept } from '../src/lib/protocol/types-themes';

const LIB = path.join(__dirname, '../src/lib');
const src = (f: string) => fs.readFileSync(path.join(LIB, f), 'utf8');

class Store {
  m = new Map<string, string>();
  getItem(k: string) {
    return this.m.has(k) ? this.m.get(k)! : null;
  }
  setItem(k: string, v: string) {
    this.m.set(k, String(v));
  }
  removeItem(k: string) {
    this.m.delete(k);
  }
}
const g = globalThis as unknown as { localStorage?: Store };
const FAILS = 'lumen.look.fails';

/** A theme built on Phosphor, saved by the person (square corners, pixel icons, Silkscreen). */
const MINE: ThemeKept = { theme: { ...(structuredClone(phosphor) as unknown as Theme), id: 'my-phosphor', name: 'My Phosphor', by: 'person' }, version: 3, savedAt: 1, savedBy: 'person' };

type Inner = { showing: (force: boolean) => Promise<void>; busy: Promise<void> };

async function fresh() {
  vi.resetModules();
  const m = await import('../src/lib/theme/looks.svelte');
  const L = m.looks;
  L.app = null;
  L.safe = null;
  L.refused = null;
  L.refusedId = null;
  L.listed = true;
  L.choose(null);
  L.setList({ themes: [MINE], defaultTheme: 'lumen' });
  return { L, inner: L as unknown as Inner, m };
}

beforeEach(() => {
  g.localStorage = new Store();
});
afterEach(() => {
  delete g.localStorage;
  vi.restoreAllMocks();
});

describe('item 51: a pick always ends in the look or a reason', () => {
  it('one change that throws no longer breaks every pick after it (proven: busy stayed rejected)', async () => {
    // Today's cause, shown on the bare pattern: a rejected link makes every later .then skip its work.
    let ran = 0;
    let chain: Promise<void> = Promise.resolve();
    chain = chain.then(() => Promise.reject(new Error('a field this Lumen cannot read')));
    chain = chain.then(() => void ran++);
    await chain.catch(() => {});
    expect(ran).toBe(0);

    const { L, inner } = await fresh();
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    const calls: string[] = [];
    inner.showing = vi.fn(async () => {
      calls.push(L.wantedId);
      if (calls.length === 1) throw new Error('its icon set is not one this Lumen knows.');
    });
    L.choose('my-phosphor');
    await expect(L.decide()).resolves.toBeUndefined();
    // She reads why, on top and on the card.
    expect(L.refused).toMatch(/^Lumen couldn't put My Phosphor on: its icon set is not one this Lumen knows\. The look before is back\.$/);
    expect(L.refusedId).toBe('my-phosphor');
    // And the next pick is carried out.
    await L.use('phosphor');
    expect(calls).toEqual(['my-phosphor', 'phosphor']);
    expect(L.refused).toBeNull();
    expect(L.refusedId).toBeNull();
  });

  it('a theme refused twice in a row is still held at a start, but a pick of it tries it again (proven: it stayed "failed")', async () => {
    const { L, inner } = await fresh();
    const real = inner.showing.bind(L);
    // At a start (no pick), two refusals in a row still mean a safe start with Next: kept as it was.
    g.localStorage!.setItem(FAILS, JSON.stringify({ key: 'my-phosphor@3', n: 2 }));
    L.choose('my-phosphor');
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    await real(false);
    expect(L.safe).toBe('failed');
    expect(L.shownId).toBe('lumen');
    // Her pick: the count is forgotten before it is shown, so it is put on and judged again, not held.
    const seen: { safe: string | null; fails: string | null }[] = [];
    inner.showing = vi.fn(async () => void seen.push({ safe: L.safe, fails: g.localStorage!.getItem(FAILS) }));
    await L.use('my-phosphor');
    expect(seen).toEqual([{ safe: null, fails: null }]);
    expect(L.safe).toBeNull();
  });

  it("another theme's count is left alone by a pick", async () => {
    const { L, inner } = await fresh();
    inner.showing = vi.fn(async () => {});
    g.localStorage!.setItem(FAILS, JSON.stringify({ key: 'other@1', n: 1 }));
    await L.use('my-phosphor');
    expect(g.localStorage!.getItem(FAILS)).toBe(JSON.stringify({ key: 'other@1', n: 1 }));
  });

  it('the card of the theme refused says so, in the red of a problem', () => {
    const s = src('theme/ThemesSection.svelte');
    expect(s).toMatch(/class:lk-no=\{looks\.refusedId === t\.id/);
    expect(s).toMatch(/looks\.refusedId === t\.id \? WT\.notUsed/);
    expect(src('theme/themes.css')).toMatch(/\.sett \.lk-by\.lk-no \{\s*color: var\(--color-red\);/);
    expect(src('theme/words.ts')).toMatch(/notUsed: "Couldn't be used here"/);
  });
});

describe("item 52: no Back to Next's look in Appearance", () => {
  it('the key and its menu item are gone, with what only they used', () => {
    const s = src('theme/ThemesSection.svelte');
    expect(s).not.toMatch(/ResetKey|backToNext|act\('reset'|lk-tools/);
    expect(src('theme/ResetKey.svelte')).not.toMatch(/inline = false|\{#if inline\}/);
    expect(src('theme/themes.css')).not.toMatch(/\.lk-tools/);
    expect(src('screens/settings/words-r23s-look.ts')).not.toMatch(/backToNext/);
  });

  it('the floating key after a refusal and the command stay', () => {
    expect(src('theme/looks.svelte.ts')).toMatch(/import\('\.\/ResetKey\.svelte'\)/);
    expect(src('theme/commands.ts')).toMatch(/WT\.reset/);
  });

  it('picking Next does all the key did: every count forgotten, safe start ended, Next put on again', async () => {
    const { L, inner } = await fresh();
    const forced: boolean[] = [];
    inner.showing = vi.fn(async (force: boolean) => void forced.push(force));
    g.localStorage!.setItem(FAILS, JSON.stringify({ key: 'my-phosphor@3', n: 2 }));
    L.safe = 'failed';
    L.refused = 'Lumen didn’t use My Phosphor.';
    L.refusedId = 'my-phosphor';
    await L.use('lumen');
    expect(g.localStorage!.getItem(FAILS)).toBeNull();
    expect(L.safe).toBeNull();
    expect(L.refused).toBeNull();
    expect(L.refusedId).toBeNull();
    expect(L.choice).toBe('lumen');
    expect(forced).toEqual([true]);
  });
});
