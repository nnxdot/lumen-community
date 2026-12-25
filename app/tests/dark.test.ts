// The dark theme (polish 26, docs/reports/R8-DARK.md): dark.css holds what tools/dark.mjs works out, every colour token
// of the light theme has a dark value, the beam's dark colours are the dark ramps', the swatches show each accent's key
// as the theme draws it, and the theme is kept and put on the root.
import { afterEach, describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { DARK, DARK_ACCENTS, TERMINAL, cr } from '../tools/dark.mjs';
import { ACCENTS, ACCENT_COLOUR } from '../src/lib/accent';
import { applyTheme, darkFor, setTheme, themeNow } from '../src/lib/theme';

const read = (f: string) => fs.readFileSync(new URL(f, import.meta.url), 'utf8');
const dark = read('../src/lib/styles/dark.css');
const rule = (css: string, sel: string) => {
  const i = css.indexOf(sel + ' {');
  return i < 0 ? '' : css.slice(i, css.indexOf('\n}', i));
};
const decls = (body: string) => Object.fromEntries([...body.matchAll(/--([a-z0-9-]+): ([^;]+);/g)].map((m) => [m[1], m[2].trim()]));
const darkRoot = decls(rule(dark, ":root[data-theme='dark']"));
const darkAccent = (a: string) => (a === 'teal' ? decls(dark.slice(dark.indexOf('/* tool:accents:begin */')).split('\n}')[0]) : decls(rule(dark, `:root[data-theme='dark'][data-accent='${a}']`)));

describe('the dark theme’s tokens', () => {
  it('dark.css holds what tools/dark.mjs works out', () => {
    for (const [k, v] of Object.entries(DARK as Record<string, string>)) expect(darkRoot['color-' + k], k).toBe(v);
    for (const a of ACCENTS) for (const [k, v] of Object.entries((DARK_ACCENTS as Record<string, Record<string, string>>)[a])) expect(darkAccent(a)['color-' + k], `${a} ${k}`).toBe(v);
  });
  it('gives every colour token of the light theme a dark value, in every accent', () => {
    const app = read('../src/app.css');
    const theme = app.slice(app.indexOf('@theme {'), app.indexOf('\n}', app.indexOf('@theme {')));
    const light = [...theme.matchAll(/--(color-[a-z0-9-]+): (#[0-9a-f]{3,8}|rgba?\([^)]*\))/g)].map((m) => m[1]);
    // The other stylesheets' own colour tokens, light at :root.
    for (const f of ['../src/lib/styles/shell.css', '../src/lib/styles/keys.css', '../src/lib/screens/settings/settings.css', '../src/lib/screens/compose/compose.css', '../src/lib/styles/dark.css'])
      for (const m of rule(read(f), ':root').matchAll(/--((?:color|shadow)-[a-z0-9-]+): (#[0-9a-f]{3,8}|rgba?\(|0 )/g)) light.push(m[1]);
    expect(light.length).toBeGreaterThan(100);
    for (const t of new Set(light)) {
      const has = t in darkRoot || ACCENTS.every((a) => t in darkAccent(a));
      expect(has, `${t} has no dark value`).toBe(true);
    }
    // The tokens the accents change in light change in dark too, for every accent.
    for (const a of ACCENTS) for (const k of ['acc', 'acc-hov', 'acc-on', 'acc-ring', 'acc-pale', 'acc-tx', 'ground-side', 'side-hov', 'side-sel', 'key-soft', 'key-soft-hov']) expect(darkAccent(a)['color-' + k], `${a} ${k}`).toBeTruthy();
  });
  it('holds 4.5:1 for the dark ink on every dark surface, and for the terminal’s palette', () => {
    const d = DARK as Record<string, string>;
    // Round 26 (lane look): the chosen row is the accent's pale tint (sel follows acc-pale), so it is held in every accent.
    const acc = DARK_ACCENTS as Record<string, Record<string, string>>;
    const at = (v: string, a = 'teal') => (v.startsWith('var(--color-') ? acc[a][v.slice(12, -1)] ?? d[v.slice(12, -1)] : v);
    for (const g of ['g', 'pop', 's1', 's2', 'hov', 'sel', 'head', 'ground-list', 'ground-side']) for (const t of ['tx', 'm1', 'm2']) for (const a of ACCENTS) expect(cr(d[t], at(d[g], a)), `${a} ${t} on ${g}`).toBeGreaterThanOrEqual(4.5);
    for (const v of Object.values(TERMINAL as Record<string, string>)) expect(cr(v, d.g)).toBeGreaterThanOrEqual(4.5);
    // Warm near-black: never pure black, red at least blue on every ground.
    for (const g of ['g', 'ground-list', 'ground-side', 'pop']) {
      const [r, , b] = [1, 3, 5].map((i) => parseInt(d[g].slice(i, i + 2), 16));
      expect(r, g).toBeGreaterThan(16);
      expect(r, g).toBeGreaterThanOrEqual(b);
    }
  });
});

describe('the beam in dark', () => {
  // Round 14 (lane solar, the comet): a working beam is one colour, the agent's, in both themes; no oil ramp is left.
  it('keeps no colour of the oil\'s', () => {
    expect(dark).not.toMatch(/--beam-[abfg]:/);
  });
  it('breathes a waiting request in the dark amber', () => {
    expect(darkRoot['beam-amber']).toBe([1, 3, 5].map((i) => parseInt((DARK as Record<string, string>).amber.slice(i, i + 2), 16)).join(' '));
  });
  it('shows each accent’s swatch as its key: light as before, dark as the dark key', () => {
    const light = decls(rule(dark, ':root'));
    for (const a of ACCENTS) {
      expect(light['color-sw-' + a]).toBe(ACCENT_COLOUR[a]);
      expect(darkRoot['color-sw-' + a]).toBe((DARK_ACCENTS as Record<string, Record<string, string>>)[a].acc);
    }
  });
});

describe('the theme on the root', () => {
  const store = new Map<string, string>();
  let attr: string | null = null;
  let systemDark = false;
  const g = globalThis as unknown as Record<string, unknown>;
  g.localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };
  g.document = { documentElement: { setAttribute: (_: string, v: string) => (attr = v), removeAttribute: () => (attr = null), getAttribute: () => attr } };
  g.matchMedia = () => ({ matches: systemDark, addEventListener() {} });
  afterEach(() => {
    store.clear();
    attr = null;
    systemDark = false;
  });
  it('puts dark on the root for Dark, and for Match the system when the system is dark', () => {
    setTheme('dark');
    expect(attr).toBe('dark');
    setTheme('light');
    expect(attr).toBe(null);
    setTheme('system');
    expect(attr).toBe(null);
    systemDark = true;
    expect(darkFor('system')).toBe(true);
    applyTheme(themeNow());
    expect(attr).toBe('dark');
  });
});
