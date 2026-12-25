// Round 26, lane look (docs/reports/R26-LOOK.md): the approved base colours (item 35), the keys as one family (item 39)
// and the working row's glow and line a theme can restyle (item 42).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { ACCENT_SETS, cr } from '../tools/accents.mjs';
import { DARK, DARK_ACCENTS } from '../tools/dark.mjs';
import lumen from '../src/lib/theme/builtin/lumen.json';
import phosphor from '../src/lib/theme/builtin/phosphor.json';
import { checkTheme, CSS_HOOKS, TOKENS } from '../src/lib/theme/format';
import { compile } from '../src/lib/theme/compile';
import { workLook, workProblems } from '../src/lib/theme/work';
import type { Theme } from '../src/lib/protocol/types-themes';

const read = (f: string) => fs.readFileSync(new URL(f, import.meta.url), 'utf8');
const L = lumen.modes.light as Record<string, string>;
const D = lumen.modes.dark as Record<string, string>;
const base = { ...(lumen as unknown as Theme), id: 'worky', name: 'Worky', by: 'agent' as const, modes: { light: {}, dark: {} } };

describe('item 35: the approved base look (r26-notes/gen7.py)', () => {
  const NEW_L = { g: '#fbfaf7', 'ground-detail': '#fbfaf7', 'ground-list': '#eeebe4', side: '#eeebe4', line: '#d6d0c5', rule: '#e4dfd6', tx: '#1a1917', m1: '#4b4741', m2: '#67625a', acc: '#0c6f61', 'acc-tx': '#0c6f61', 'acc-pale': '#d9ebe5', 'acc-hov': '#09584d', raise: '#ffffff', pop: '#ffffff', chosen: '#ffffff', s2: '#e6e2da', amber: '#8f4c00', amberbg: '#ffedcc', amberline: '#eccb8c', blue: '#2459b8', green: '#1a6f43', mine: '#e8e3d8' };
  const NEW_D = { g: '#1e1d1b', 'ground-detail': '#1e1d1b', 'ground-list': '#141312', side: '#141312', line: '#3d3b37', rule: '#2d2b28', tx: '#f0ece6', m1: '#c2beb8', m2: '#a39f99', acc: '#1f8373', 'acc-tx': '#63c4b1', 'acc-pale': '#19332d', raise: '#292724', pop: '#292724', s2: '#32302d', amber: '#e3a550', amberbg: '#3b2c14', amberline: '#6a4e22', blue: '#82abf2', green: '#6fc493', mine: '#34312d' };
  it("Next's own theme file holds the drawing's values in light and dark", () => {
    // The theme tool writes #fff for #ffffff: read both as the long one.
    const long = (v: string | undefined) => (v && /^#[0-9a-f]{3}$/i.test(v) ? '#' + [...v.slice(1)].map((c) => c + c).join('') : v)?.toLowerCase();
    for (const [k, v] of Object.entries(NEW_L)) expect(long(L[k]), `light ${k}`).toBe(v);
    for (const [k, v] of Object.entries(NEW_D)) expect(long(D[k]), `dark ${k}`).toBe(v);
  });
  it('the chosen row is the accent tint, the main key the accent, working the accent as text', () => {
    expect(L['side-sel']).toBe((ACCENT_SETS as Record<string, Record<string, string>>).teal.sideSel);
    expect(D['side-sel']).toBe('var(--color-acc-pale)');
    for (const m of [L, D]) {
      expect(m.sel).toBe('var(--color-acc-pale)');
      expect([m['ink-key'], m['ink-key-tx'], m['ink-key-hov']]).toEqual(['var(--color-acc)', 'var(--color-acc-on)', 'var(--color-acc-hov)']);
      expect(m.work).toBe('var(--color-acc-tx)');
    }
  });
  it('every accent holds 4.5:1: the inks on the chosen row, the accent words on its tints, white on its key', () => {
    for (const [a, s] of Object.entries(ACCENT_SETS as Record<string, Record<string, string>>)) {
      for (const t of ['m1', 'm2']) expect(cr(s[t], s.pale), `${a} light ${t} on the chosen row`).toBeGreaterThanOrEqual(4.5);
      expect(cr(L.tx, s.pale), `${a} light tx on the chosen row`).toBeGreaterThanOrEqual(4.5);
      for (const g of [s.pale, s.ring, L.g, L['ground-list']]) expect(cr(s.tx, g), `${a} light accent words on ${g}`).toBeGreaterThanOrEqual(4.5);
      expect(cr('#ffffff', s.acc), `${a} white on the key`).toBeGreaterThanOrEqual(4.5);
      const d = (DARK_ACCENTS as Record<string, Record<string, string>>)[a];
      for (const t of ['tx', 'm1', 'm2']) expect(cr((DARK as Record<string, string>)[t], d['acc-pale']), `${a} dark ${t} on the chosen row`).toBeGreaterThanOrEqual(4.5);
      expect(cr(d['acc-on'], d.acc), `${a} dark words on the key`).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('Next passes every theme check, and Phosphor keeps its own colours', () => {
    expect(checkTheme(lumen as unknown as Theme)).toEqual([]);
    expect((phosphor.modes.light as Record<string, string>).g).toBe('#F2EDE0');
    expect(checkTheme(phosphor as unknown as Theme)).toEqual([]);
  });
});

describe('item 39: the keys as one family (r26-notes/10-keys.html)', () => {
  const keys = read('../src/lib/styles/keys.css');
  const solar = read('../src/lib/styles/r14-solar.css');
  it('a text key is the card with a line, the soft fill under the pointer; one that removes has a red line', () => {
    expect(keys).toMatch(/\.btn\.out \{[^}]*background: var\(--color-raise\);[^}]*box-shadow: inset 0 0 0 1px var\(--color-line\);/);
    expect(keys).toMatch(/\.btn\.out:not\(\[aria-disabled='true'\]\):hover \{\s*background: var\(--color-key-soft\);/);
    expect(keys).toMatch(/\.btn\.danger \{[^}]*box-shadow: inset 0 0 0 1px var\(--color-redline\);[^}]*color: var\(--color-red\);/);
  });
  it('a bar key is bare, the soft disc under the pointer, the accent tint while open; a key standing alone is the card', () => {
    expect(keys).toMatch(/\.ib\.on,\s*\.ib\[aria-expanded='true'\],\s*\.ib\[data-state='open'\] \{\s*background: var\(--color-acc-pale\);\s*color: var\(--color-acc-tx\);/);
    expect(keys).toMatch(/\.ib:where\([^)]*\)\):hover \{\s*background: var\(--color-key-soft\);\s*color: var\(--color-tx\);/);
    expect(keys).toMatch(/:root \.k-alone,[^{]*:root \.msg\.q \.qmore \{\s*background: var\(--color-raise\);\s*box-shadow: inset 0 0 0 1px var\(--color-line\);\s*color: var\(--color-tx\);/);
  });
  it('the main key not available is the accent, faded, never a grey key', () => {
    // Faded to 40% as the drawing has it (nx.css .off), over inbox.css's opacity 1 for the grey key it was.
    expect(keys).toMatch(/\.btn\.pri\[aria-disabled='true'\],\s*\.send\[aria-disabled='true'\],\s*:root \.vtype \.send\[aria-disabled='true'\] \{\s*background: var\(--color-acc\);[^}]*opacity: 0\.4;/);
    expect(read('../src/lib/styles/inbox.css').indexOf('.btn.pri[aria-disabled')).toBeGreaterThan(-1);
    expect(keys).toMatch(/\.k\[aria-disabled='true'\] \{\s*opacity: 0\.4;/);
  });
  it('no key in the shared sheets draws a grey disc of the ink any more', () => {
    expect(solar).not.toMatch(/var\(--duo-key/);
    expect(solar).toMatch(/:root \.r10arrow\.k \{[^}]*background: var\(--color-raise\);/);
    // The dictation bar's ✕ is a bar key: no disc at rest.
    expect(read('../src/lib/voice/voice.css')).toMatch(/\.vdx \{[^}]*background: transparent;/);
  });
});

describe('item 42: a theme restyles the working line and glow', () => {
  it('the hooks are the same in the app and the engine, and drawn by the app', () => {
    expect(CSS_HOOKS).toContain('wkl');
    expect(CSS_HOOKS).toContain('wkg');
    expect(read('../../crates/lumen-proto/src/theme.rs')).toMatch(/"wkl", "wkg",/);
    expect(read('../src/lib/ui/Beam.svelte')).toMatch(/class:wkl=\{size === 'line'\}/);
    expect(read('../src/lib/ui/Comet.svelte')).toMatch(/class="comet wkg"/);
  });
  it('a theme without work is as before: no attribute, no property, every check passes', () => {
    expect(workLook(undefined)).toEqual({ props: '', attrs: {} });
    const c = compile({ theme: base, version: 1, savedAt: 0, savedBy: 'agent' });
    for (const k of ['work-line', 'work-line-shape', 'work-glow', 'work-glow-shape']) expect(c.attrs[k]).toBeUndefined();
    expect(c.css).not.toMatch(/--wk-/);
    expect(checkTheme(base)).toEqual([]);
  });
  it('a theme that sets every part is applied: colour, thickness, speed, shape', () => {
    const t = { ...base, work: { line: { colour: 'acc', thickness: 4, speed: 'slow', shape: 'square' }, glow: { colour: 'amber', thickness: 1, speed: 'still', shape: 'ring' } } } as Theme;
    expect(checkTheme(t)).toEqual([]);
    const c = compile({ theme: t, version: 1, savedAt: 0, savedBy: 'agent' });
    expect(c.attrs).toMatchObject({ 'work-line': 'slow', 'work-line-shape': 'square', 'work-glow': 'still', 'work-glow-shape': 'ring' });
    expect(c.css).toMatch(/:root:root\[data-look="worky"\] \{[^}]*--wk-line-c: var\(--color-acc\); --wk-glow-c: var\(--color-amber\); --wk-line-h: 4px; --wk-glow-w: 1px;/);
    const look = read('../src/lib/theme/look.ts');
    for (const k of ['work-line', 'work-line-shape', 'work-glow', 'work-glow-shape']) expect(look).toContain(`'${k}'`);
  });
  it('what it refuses says why, as the engine does (the shared cases hold both to it)', () => {
    const p = workProblems({ work: { line: { colour: 'teal', thickness: 9, speed: 'warp' as never, shape: 'wavy' as never }, glow: { thickness: 2.5, shape: 'square' as never } } }, TOKENS);
    expect(p).toHaveLength(6);
    expect(p[0]).toBe('work.line.colour "teal" must be "agent" (each agent\'s own colour) or a token name (theme get lumen lists them).');
    expect(p).toContain('work.line.thickness must be a whole number of pixels from 1 to 4, not 9.');
    expect(p).toContain('work.glow.shape must be comet or ring.');
    expect(checkTheme({ ...base, css: '.wkl { color: var(--color-acc) } .wkg { border-radius: 0; padding: 2px }' })).toEqual([]);
  });
  it('the styles draw each part from the theme, and today when it says nothing', () => {
    const css = read('../src/lib/styles/comet.css');
    expect(css).toMatch(/\.comet \{[^}]*padding: var\(--wk-glow-w, 3px\);\s*color: var\(--wk-glow-c, var\(--cm\)\);/);
    expect(css).toMatch(/:root \.bmr\.bm-line \{\s*color: var\(--wk-line-c, var\(--beam-c, var\(--color-acc-tx\)\)\);\s*height: var\(--wk-line-h, 2px\);/);
    for (const a of ["data-look-work-glow='slow'", "data-look-work-glow='still'", "data-look-work-glow-shape='ring'", "data-look-work-line='fast'", "data-look-work-line='still'", "data-look-work-line-shape='square'"]) expect(css).toContain(a);
    expect(css).not.toMatch(/var\(--cm\) 75%/);
  });
  it("Phosphor's strip is its own work.line", () => {
    expect((phosphor as unknown as Theme).work).toEqual({ line: { thickness: 4, shape: 'square' } });
  });
});
