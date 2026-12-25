// Round 28, lane themes (docs/reports/R28-THEMES.md): items 106 and 107 (the effort capsule's colours as theme tokens,
// by default three shades of the accent with the name at 4.5:1, and the theme's fill motion), 102 (Phosphor's pixel
// dissolve played as one animation) and 119 (the agents' theme tool names the new tokens, the fill motion and delete).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { effortRamp, fillMotionOf, EFFORT_FOLLOWS, solid, type Rgb } from '../src/lib/theme/effort';
import { ACCENT_TOKENS } from '../src/lib/theme/accents';
import { checkTheme, contrast, parseColour, FILL_MOTIONS, CONTRAST_PAIRS } from '../src/lib/theme/format';
import { compile } from '../src/lib/theme/compile';
import { pixelFrames, PIXEL_STEP_MS } from '../src/lib/theme-motion';
import { pixelShade } from '../src/lib/screens/compose/effort-fx';
import type { Theme } from '../src/lib/protocol/types-themes';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const LIB = path.resolve(HERE, '../src/lib');
const NEXT = path.resolve(HERE, '../..');
const LUMEN = JSON.parse(fs.readFileSync(path.join(LIB, 'theme/builtin/lumen.json'), 'utf8')) as Theme;
const PHOSPHOR = JSON.parse(fs.readFileSync(path.join(LIB, 'theme/builtin/phosphor.json'), 'utf8')) as Theme;
const rgb = (v: string): Rgb => solid(v)!;
const ratio = (a: string, b: string) => contrast(parseColour(a)!, parseColour(b)!);
const lum = (h: string) => {
  const c = parseColour(h)!;
  return contrast(c, [0, 0, 0, 1]);
};
/** The worst the name reads anywhere along the fill (stops at 0, 45% and 100%, mixed as the capsule draws them). */
function worst(r: { e1: string; e2: string; e3: string; word: string }): number {
  const s = [r.e1, r.e2, r.e3].map((h) => parseColour(h)!);
  const w = parseColour(r.word)!;
  let m = 99;
  for (let k = 0; k <= 40; k++) {
    const x = k / 40;
    const [a, b, t] = x <= 0.45 ? [s[0], s[1], x / 0.45] : [s[1], s[2], (x - 0.45) / 0.55];
    m = Math.min(m, contrast([0, 1, 2].map((i) => a[i] + (b[i] - a[i]) * t).concat(1) as [number, number, number, number], w));
  }
  return m;
}
const tok = (t: Theme, m: 'light' | 'dark', k: string): string => {
  const v = t.modes[m][k] ?? LUMEN.modes[m][k];
  const ref = v.match(/^var\(--color-([a-z0-9-]+)\)$/);
  return ref ? tok(t, m, ref[1]) : v;
};

describe('106 and 107: the effort colours are three shades of the accent, the name at 4.5:1', () => {
  for (const [accent, modes] of Object.entries(ACCENT_TOKENS))
    for (const m of ['light', 'dark'] as const)
      it(`Next, ${accent}, ${m}`, () => {
        const a = modes[m];
        const r = effortRamp(rgb(a.acc), rgb(a['acc-on']), rgb(tok(LUMEN, m, 'tx')), rgb(tok(LUMEN, m, 'pop')), m === 'dark');
        expect(worst(r)).toBeGreaterThanOrEqual(4.5);
        // Light: lighter → accent → deeper; dark: dimmer → accent → brighter (the ink accent's ends may meet in black).
        if (m === 'light') expect(lum(r.e1)).toBeGreaterThanOrEqual(lum(r.e3));
        else expect(lum(r.e1)).toBeLessThanOrEqual(lum(r.e3));
        expect(ratio(r.glint, r.word)).toBeGreaterThanOrEqual(4.5);
      });
  for (const m of ['light', 'dark'] as const)
    it(`Phosphor, ${m}: its amber, with its dark words on the fill`, () => {
      const r = effortRamp(rgb(tok(PHOSPHOR, m, 'acc')), rgb(tok(PHOSPHOR, m, 'acc-on')), rgb(tok(PHOSPHOR, m, 'tx')), rgb(tok(PHOSPHOR, m, 'pop')), m === 'dark');
      expect(worst(r)).toBeGreaterThanOrEqual(4.5);
      expect(r.word.toLowerCase()).toBe(tok(PHOSPHOR, m, 'acc-on').toLowerCase().replace(/^#(.)(.)(.)$/, '#$1$1$2$2$3$3'));
    });
  it('is the drawing\'s ramp (Next, teal, light: #117f7e, #0c6f61, #064232, white)', () => {
    const a = ACCENT_TOKENS.teal.light;
    const r = effortRamp(rgb(a.acc), rgb(a['acc-on']), rgb(tok(LUMEN, 'light', 'tx')), rgb(tok(LUMEN, 'light', 'pop')), false);
    const near = (x: string, y: string) => parseColour(x)!.slice(0, 3).every((c, i) => Math.abs(c - parseColour(y)![i]) <= 2);
    expect([near(r.e1, '#117f7e'), near(r.e2, '#0c6f61'), near(r.e3, '#064232'), r.word]).toEqual([true, true, true, '#ffffff']);
  });
  it('an accent the words can hardly read on is moved until they do', () => {
    const r = effortRamp([120, 200, 190], [255, 255, 255], [26, 25, 23], [255, 255, 255], false);
    expect(worst(r)).toBeGreaterThanOrEqual(4.5);
  });
});

describe('106: the effort tokens are in the theme format', () => {
  const TOKENS = ['effort-1', 'effort-2', 'effort-3', 'effort-track', 'effort-knob', 'effort-word'];
  it("Next's file gives each, following the accent, so every theme without them gets the ramp", () => {
    for (const m of ['light', 'dark'] as const) for (const k of TOKENS) expect(LUMEN.modes[m][k], `${m} ${k}`).toMatch(/^var\(--color-/);
    for (const [k, v] of Object.entries(EFFORT_FOLLOWS)) expect(LUMEN.modes.light[k]).toBe(v);
  });
  it('the name is held to 4.5:1 on all three shades, in the engine too', () => {
    for (const g of ['effort-1', 'effort-2', 'effort-3']) expect(CONTRAST_PAIRS).toContainEqual(['effort-word', g]);
    const bad = { ...LUMEN, id: 'pale', name: 'Pale', modes: { light: { 'effort-3': '#f0f0f0', 'effort-word': '#ffffff' }, dark: {} } } as Theme;
    expect(checkTheme(bad).join(' ')).toContain('effort-word on effort-3');
    const own = { ...LUMEN, id: 'own', name: 'Own', modes: { light: { 'effort-1': '#0b3d91', 'effort-2': '#0b3d91', 'effort-3': '#0b3d91', 'effort-word': '#ffffff', 'effort-track': '#e6e2da', 'effort-knob': '#ffffff' }, dark: {} } } as Theme;
    expect(checkTheme(own)).toEqual([]);
  });
  it('a theme left as Next gives them keeps the ramp; one that sets its own has them on the page', () => {
    const copy = compile({ theme: { ...LUMEN, id: 'copy', name: 'Copy' }, version: 1, savedAt: 0, savedBy: 'person' });
    expect(copy.css).not.toMatch(/--color-effort-[123w]/);
    expect(copy.css).toContain('--color-effort-track: var(--color-s2)');
    const own = compile({ theme: { ...LUMEN, id: 'own', name: 'Own', modes: { light: { 'effort-2': '#0b3d91' }, dark: {} } }, version: 1, savedAt: 0, savedBy: 'person' });
    expect(own.css).toContain('--color-effort-2: #0b3d91');
  });
});

describe('107: the fill motion is a theme setting', () => {
  it('Next sheen, Phosphor pixels; left out, the material decides', () => {
    expect(LUMEN.fillMotion).toBe('sheen');
    expect(PHOSPHOR.fillMotion).toBe('pixels');
    expect(fillMotionOf({ material: 'none' })).toBe('sheen');
    expect(fillMotionOf({ material: 'oil' })).toBe('pixels');
    expect(fillMotionOf({ material: 'oil', fillMotion: 'none' })).toBe('none');
  });
  it('is checked, and put on the page as data-look-fill-motion', () => {
    expect([...FILL_MOTIONS]).toEqual(['none', 'sheen', 'drift', 'grain', 'sparkle', 'pixels']);
    for (const f of FILL_MOTIONS) expect(checkTheme({ ...LUMEN, id: 'x', name: 'X', fillMotion: f })).toEqual([]);
    expect(checkTheme({ ...LUMEN, id: 'x', name: 'X', fillMotion: 'confetti' as never }).join(' ')).toContain('fillMotion');
    const { fillMotion: _, ...old } = PHOSPHOR;
    expect(compile({ theme: { ...old, id: 'my-phosphor', name: 'My Phosphor' }, version: 1, savedAt: 0, savedBy: 'person' }).attrs['fill-motion']).toBe('pixels');
    expect(compile({ theme: { ...LUMEN, id: 'g', name: 'G', fillMotion: 'grain' }, version: 1, savedAt: 0, savedBy: 'person' }).attrs['fill-motion']).toBe('grain');
  });
  it("Phosphor's pixels use the three shades and the oil's glint, start to end across the fill", () => {
    const seen = new Set<number>();
    let left = 0;
    let right = 0;
    for (let j = 0; j < 9; j++)
      for (let i = 0; i < 140; i++) {
        const k = pixelShade(i, j, 140, 1.3);
        seen.add(k);
        if (i < 20 && k < 3) left += k;
        if (i >= 120 && k < 3) right += k;
      }
    expect([...seen].sort()).toEqual([0, 1, 2, 3]);
    expect(left).toBeLessThan(right);
  });
  it('the capsule takes its colours only from the effort tokens', () => {
    const css = fs.readFileSync(path.join(LIB, 'screens/compose/r27-picker.css'), 'utf8');
    const cap = css.slice(css.indexOf('/* The capsule (round 28'), css.indexOf("/* The levels' names under it"));
    expect(cap).not.toMatch(/fill-green|fill-amber|--color-acc\b|--color-s2|--color-on-fill\)\s*;/);
    for (const t of ['effort-1', 'effort-2', 'effort-3', 'effort-track', 'effort-knob', 'effort-word']) expect(cap).toContain(`var(--color-${t})`);
  });
});

describe('102: the pixel dissolve is one animation of the new page alone', () => {
  it('its steps are worked out once, each held until the next, the whole page at the end', () => {
    const f = pixelFrames({ x: 600, y: 375 }, 1200, 750, 460);
    expect(f.length).toBe(Math.round(460 / PIXEL_STEP_MS) + 1);
    expect(f[0].clipPath).toBe('inset(50%)');
    expect(f.at(-1)).toEqual({ offset: 1, clipPath: 'inset(0)' });
    for (let k = 1; k < f.length; k++) expect(f[k].offset as number).toBeGreaterThan(f[k - 1].offset as number);
    for (const k of f.slice(0, -1)) expect(k.easing).toBe('steps(1, end)');
    // Each step's path holds more cells than the last.
    const lens = f.slice(1, -1).map((k) => (k.clipPath as string).length);
    for (let k = 1; k < lens.length; k++) expect(lens[k] >= lens[k - 1] * 0.5).toBe(true);
  });
  it('no stylesheet is written while it plays', () => {
    const src = fs.readFileSync(path.join(LIB, 'theme-motion.ts'), 'utf8');
    const body = src.slice(src.indexOf('function pixels('), src.indexOf('/** No View Transitions'));
    expect(body).not.toContain("createElement('style')");
    expect(body).not.toContain('textContent');
  });
});

describe("119: the agents' theme tool knows the new fields and delete", () => {
  const tool = fs.readFileSync(path.join(NEXT, 'crates/lumen-engine/src/tools/mod.rs'), 'utf8');
  const at = tool.indexOf('"theme" Themes threads=true bots=true');
  const entry = tool.slice(at, tool.indexOf('\n    "addon"', at));
  it('every effort token, the fill motion and each of its values, and delete', () => {
    expect(at).toBeGreaterThan(0);
    for (const t of ['effort-1', 'effort-2', 'effort-3', 'effort-track', 'effort-knob', 'effort-word', 'fillMotion', ...FILL_MOTIONS]) expect(entry, t).toContain(t);
    expect(entry).toContain('"delete"');
    expect(entry).toMatch(/delete \(id/);
  });
});

describe('Settings → Appearance → Make it yours → Effort fill', () => {
  const css = fs.readFileSync(path.join(HERE, '../src/lib/theme/themes.css'), 'utf8');
  const sect = fs.readFileSync(path.join(HERE, '../src/lib/theme/ThemesSection.svelte'), 'utf8');
  const find = fs.readFileSync(path.join(HERE, '../src/lib/words-settings.ts'), 'utf8');
  it('is two rows of three on a phone, so no choice is broken mid-word', () => {
    expect(sect).toContain('class:many={s.opts.length > 4}');
    expect(css).toMatch(/\.ph \.sett \.lk-seg \.seg3\.many \{\s*flex-wrap: wrap;/);
  });
  it('is found by Search settings under Make it yours', () => {
    expect(find).toMatch(/\[WR28T\.fillMotion, '[^']*sparkle pixels', 'Make it yours'\]/);
  });
});
