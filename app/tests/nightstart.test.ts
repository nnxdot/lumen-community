// Round 23, lane nightstart. Sam: "on mobile if the last synced custom lumen theme was dark, and you reopen the app, it
// shouldn't go to default white to flash bang me at 3am". What is kept of the look last shown and read back at the next
// start (src/lib/theme/ground.ts), the boot script that puts it on before any stylesheet (static/accent.js), the rule
// that keeps the kept look on until the engine's list has come (look.ts holdsKept), and no colour literal in the files
// this lane added to the app's screens' code.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { GROUND_KEY, NEXT_GROUNDS, groundFor, groundsOf, isDarkGround, keepGrounds, keptGrounds } from '../src/lib/theme/ground';
import { holdsKept } from '../src/lib/theme/look';
import type { Theme } from '../src/lib/protocol/types-themes';
import lumen from '../src/lib/theme/builtin/lumen.json';

const APP = path.join(__dirname, '..');
const NEXT = lumen as unknown as Theme;
const theme = (id: string, light: Record<string, string>, dark: Record<string, string>): Theme => ({ ...structuredClone(NEXT), id, name: id, by: 'person', modes: { light, dark } });

/** A dark custom look in both modes, as one made on the computer and synced. */
const MIDNIGHT = theme('midnight', { g: '#101418', tx: '#e8eef4' }, { g: '#0b0e11', tx: '#e8eef4' });
/** A light custom look. */
const LINEN = theme('linen', { g: '#fbf8f2' }, { g: '#24211c' });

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
const g = globalThis as unknown as { localStorage?: Store; LumenAndroid?: unknown };

describe('the grounds of a look', () => {
  it('a dark custom look is dark in both modes', () => {
    const x = groundsOf(MIDNIGHT, NEXT);
    expect(x).toEqual({ id: 'midnight', light: '#101418', dark: '#0b0e11' });
    expect(isDarkGround(x.light) && isDarkGround(x.dark)).toBe(true);
  });
  it('a light custom look is light in light and dark in dark', () => {
    const x = groundsOf(LINEN, NEXT);
    expect(isDarkGround(x.light)).toBe(false);
    expect(isDarkGround(x.dark)).toBe(true);
  });
  it("Next's own are lumen.json's", () => {
    expect(groundsOf(NEXT, NEXT)).toEqual(NEXT_GROUNDS);
    expect(NEXT_GROUNDS.light).toBe(lumen.modes.light.g);
    expect(NEXT_GROUNDS.dark).toBe(lumen.modes.dark.g);
  });
  it("a ground the theme leaves out is Next's; one given as another token follows it; a see-through one sits on Next's", () => {
    expect(groundsOf(theme('bare', {}, {}), NEXT)).toEqual({ ...NEXT_GROUNDS, id: 'bare' });
    expect(groundsOf(theme('ref', { g: 'var(--color-side)', side: '#203040' }, {}), NEXT).light).toBe('#203040');
    // Half-clear black over Next's dark ground: darker than it, never white.
    const half = groundsOf(theme('half', {}, { g: 'rgba(0, 0, 0, 0.5)' }), NEXT).dark;
    expect(isDarkGround(half)).toBe(true);
    expect(groundsOf(theme('mix', { g: 'color-mix(in srgb, #000000 50%, #ffffff)' }, {}), NEXT).light).toBe('#808080');
  });
  it("one that can't be read is Next's for that mode", () => {
    expect(groundsOf(theme('odd', { g: 'var(--color-nope)' }, { g: 'hsl(0 0% 0%)' }), NEXT)).toEqual({ ...NEXT_GROUNDS, id: 'odd' });
  });
});

describe('what is kept and read back', () => {
  let told: string[][] = [];
  beforeEach(() => {
    g.localStorage = new Store();
    told = [];
    g.LumenAndroid = { setGround: (l: string, d: string) => told.push([l, d]) };
  });
  afterEach(() => {
    delete g.localStorage;
    delete g.LumenAndroid;
  });
  it('a dark custom look: kept, read back, told to Android once', () => {
    keepGrounds(groundsOf(MIDNIGHT, NEXT));
    expect(keptGrounds()).toEqual({ id: 'midnight', light: '#101418', dark: '#0b0e11' });
    expect(groundFor(false)).toBe('#101418');
    expect(groundFor(true)).toBe('#0b0e11');
    keepGrounds(groundsOf(MIDNIGHT, NEXT));
    expect(told).toEqual([['#101418', '#0b0e11']]);
  });
  it('a light custom look', () => {
    keepGrounds(groundsOf(LINEN, NEXT));
    expect(groundFor(false)).toBe('#fbf8f2');
    expect(groundFor(true)).toBe('#24211c');
  });
  it("nothing kept, or something unsound kept: the mode's own ground, never white in dark", () => {
    expect(keptGrounds()).toBeNull();
    expect(groundFor(true)).toBe(NEXT_GROUNDS.dark);
    expect(groundFor(false)).toBe(NEXT_GROUNDS.light);
    g.localStorage!.setItem(GROUND_KEY, JSON.stringify({ id: 'x', light: 'white', dark: '#fff' }));
    expect(keptGrounds()).toBeNull();
    expect(groundFor(true)).toBe(NEXT_GROUNDS.dark);
    g.localStorage!.setItem(GROUND_KEY, '{not json');
    expect(groundFor(true)).toBe(NEXT_GROUNDS.dark);
  });
});

describe('the kept look stays on until the engine has said', () => {
  const base = { wantedId: 'midnight', known: false, listed: false, safe: false, force: false, keptId: 'midnight', showingId: 'midnight' };
  it('a synced theme not known yet, kept and showing: held', () => expect(holdsKept(base)).toBe(true));
  it('once the list has come, a theme that no longer exists falls back', () => expect(holdsKept({ ...base, listed: true })).toBe(false));
  it('a known theme goes through as always', () => expect(holdsKept({ ...base, known: true })).toBe(false));
  it('a safe start and the reset key show Next', () => {
    expect(holdsKept({ ...base, safe: true })).toBe(false);
    expect(holdsKept({ ...base, force: true })).toBe(false);
  });
  it('another theme kept, or nothing showing: not held', () => {
    expect(holdsKept({ ...base, keptId: 'linen' })).toBe(false);
    expect(holdsKept({ ...base, keptId: null })).toBe(false);
    expect(holdsKept({ ...base, showingId: 'lumen' })).toBe(false);
  });
});

/** static/accent.js run against a small stand-in for the page before any stylesheet. */
function boot(o: { theme?: string; systemDark?: boolean; ground?: unknown; material?: boolean; search?: string; look?: unknown }) {
  const attrs = new Map<string, string>();
  const style: Record<string, string> = {};
  const store = new Store();
  if (o.theme) store.setItem('lumen.theme', o.theme);
  if (o.ground !== undefined) store.setItem(GROUND_KEY, typeof o.ground === 'string' ? o.ground : JSON.stringify(o.ground));
  if (o.material) store.setItem('lumen.material', 'on');
  if (o.look) store.setItem('lumen.look', JSON.stringify(o.look));
  const root = { setAttribute: (k: string, v: string) => attrs.set(k, v), getAttribute: (k: string) => attrs.get(k) ?? null, style };
  const document = { documentElement: root, createElement: () => ({}), head: { appendChild: () => {} } };
  const matchMedia = (q: string) => ({ matches: q.includes('dark') ? !!o.systemDark : false });
  vm.runInNewContext(fs.readFileSync(path.join(APP, 'static/accent.js'), 'utf8'), { document, localStorage: store, matchMedia, location: { search: o.search ?? '' } });
  return { attrs, style };
}

describe('the first frame (static/accent.js)', () => {
  const dark = groundsOf(MIDNIGHT, NEXT);
  it('a dark custom look in Dark: its dark ground', () => {
    const r = boot({ theme: 'dark', ground: dark });
    expect(r.style.backgroundColor).toBe('#0b0e11');
    expect(r.style.colorScheme).toBe('dark');
    expect(r.attrs.get('data-mode')).toBe('dark');
  });
  it('a dark custom look in Light: its light ground, which is dark (no white)', () => {
    expect(boot({ ground: dark }).style.backgroundColor).toBe('#101418');
  });
  it('a light custom look in Light', () => {
    expect(boot({ ground: groundsOf(LINEN, NEXT) }).style.backgroundColor).toBe('#fbf8f2');
  });
  it('Match the system still follows the system at start', () => {
    const l = groundsOf(LINEN, NEXT);
    expect(boot({ theme: 'system', systemDark: true, ground: l }).style.backgroundColor).toBe('#24211c');
    expect(boot({ theme: 'system', systemDark: false, ground: l }).style.backgroundColor).toBe('#fbf8f2');
  });
  it("nothing kept, something unsound, or a safe start: the mode's own ground, never white in dark", () => {
    expect(boot({ theme: 'dark' }).style.backgroundColor).toBe(NEXT_GROUNDS.dark);
    expect(boot({}).style.backgroundColor).toBe(NEXT_GROUNDS.light);
    expect(boot({ theme: 'dark', ground: { id: 'x', light: '#fff', dark: 'white' } }).style.backgroundColor).toBe(NEXT_GROUNDS.dark);
    expect(boot({ theme: 'dark', ground: '{nope' }).style.backgroundColor).toBe(NEXT_GROUNDS.dark);
    expect(boot({ theme: 'dark', ground: dark, search: '?safe=1' }).style.backgroundColor).toBe(NEXT_GROUNDS.dark);
  });
  it("under the window's material the ground is left to it", () => {
    expect(boot({ theme: 'dark', ground: dark, material: true }).style.backgroundColor).toBeUndefined();
  });
  it('the kept look goes on with it', () => {
    const r = boot({ theme: 'dark', ground: dark, look: { id: 'midnight', attrs: { look: 'midnight', icons: 'solar' }, css: '' } });
    expect(r.attrs.get('data-look')).toBe('midnight');
  });
});

const NAMED = ['white', 'black', 'red', 'green', 'blue', 'gray', 'grey'];
function literals(text: string): string[] {
  const t = text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '').replace(/^\s*\*.*$/gm, '');
  const out = [...t.matchAll(/#[0-9a-fA-F]{3,8}\b(?![\w-])/g), ...t.matchAll(/\b(rgba?|hsla?|hwb|lab|lch|oklch|oklab)\(/g)].map((m) => m[0]);
  for (const m of t.matchAll(/(?:^|[;{\s])(?:color|background|background-color)\s*:\s*([^;}]+)/g)) for (const w of NAMED) if (new RegExp(`(^|[\\s,(])${w}($|[\\s,)])`).test(m[1])) out.push(w);
  return out;
}

describe("the lane's app code takes its colours from the theme", () => {
  for (const f of ['src/lib/theme/ground.ts', 'src/lib/theme/look.ts', 'src/lib/theme/looks.svelte.ts', 'src/lib/theme.ts']) {
    it(`${f} has no colour literal`, () => expect(literals(fs.readFileSync(path.join(APP, f), 'utf8'))).toEqual([]));
  }
  it('the boot script holds the same two grounds as lumen.json (its one fallback, before any stylesheet)', () => {
    const js = fs.readFileSync(path.join(APP, 'static/accent.js'), 'utf8');
    expect(js).toContain(`dk ? '${lumen.modes.dark.g}' : '${lumen.modes.light.g}'`);
  });
  it('the scan finds what it looks for', () => expect(literals('a { color: #fff; background: rgb(0 0 0) }')).toEqual(['#fff', 'rgb(']));
});
