// Round 12 (lane mica, docs/reports/R12-MICA.md): the window's material behind the list and the thread. The page's
// word on it, and the translucent tokens: each accent's own ground at the fill checks/r12mica.mjs settled (the list 55%
// in light and 50% in dark since round 13, with its darkened words; the thread 55% and 50%, its bar, frost and message
// box), the sidebar's twins (90% and 66%), and every word colour on them at 4.5:1 or more where the system draws its
// material flat (Mica in a window that is not in front, a Mac's sidebar in a window that is not active), each word that
// holds it on today's opaque ground.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { ACCENTS } from '../src/lib/accent';
import { material, readMaterial } from '../src/lib/window/material.svelte';

const css = (p: string) => fs.readFileSync(new URL(p, import.meta.url), 'utf8');
const mat = css('../src/lib/styles/material.css');
const app = css('../src/app.css');
const dark = css('../src/lib/styles/dark.css');

/** The declarations of the first block with exactly this selector. */
const block = (src: string, sel: string) => {
  const i = src.indexOf(`${sel} {`);
  return i < 0 ? '' : src.slice(i, src.indexOf('}', i));
};
const prop = (b: string, name: string) => b.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1]?.trim();
/** A property as the cascade has it from every block with exactly this selector: the last one that sets it. */
const last = (src: string, sel: string, name: string) => {
  let v: string | undefined;
  for (let i = src.indexOf(`${sel} {`); i >= 0; i = src.indexOf(`${sel} {`, i + 1)) v = prop(src.slice(i, src.indexOf('}', i)), name) ?? v;
  return v;
};
const accentSel = (a: string, theme: 'light' | 'dark') => (theme === 'dark' ? (a === 'teal' ? ":root[data-theme='dark']" : `:root[data-theme='dark'][data-accent='${a}']`) : a === 'teal' ? ':root' : `:root[data-accent='${a}']`);
/** A token as the page resolves it: the accent's own block, else the theme's, else the light default. */
const token = (src: string[], a: string, theme: 'light' | 'dark', name: string) => {
  const order = theme === 'dark' ? [accentSel(a, 'dark'), ":root[data-theme='dark']", accentSel(a, 'light'), ':root'] : [accentSel(a, 'light'), ':root'];
  for (const sel of order) for (const s of src) {
    const v = last(s, sel, name);
    if (v) return v;
  }
  return undefined;
};
const appTheme = app.slice(app.indexOf('@theme {'));
const hex = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const rgba = (s: string) => {
  const m = s.match(/rgb\((\d+) (\d+) (\d+) \/ ([\d.]+)\)/);
  return m ? { c: [+m[1], +m[2], +m[3]], a: +m[4] } : null;
};
const over = (top: number[], a: number, bot: number[]) => top.map((v, i) => v * a + bot[i] * (1 - a));
const lum = (c: number[]) => {
  const f = (x: number) => ((x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
};
const cr = (x: number[], y: number[]) => {
  const [a, b] = [lum(x), lum(y)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
};
/** The list's ground in a theme and accent, from app.css (light, with the @theme block for teal) and dark.css. */
const ground = (a: string, theme: 'light' | 'dark', name: string) => (theme === 'dark' ? token([dark], a, 'dark', name) : undefined) ?? token([app.replace('@theme {', ':root {')], a, 'light', name) ?? prop(appTheme, name);
/** The words on the list: ink, the two greys, and the state colours. */
const WORDS = ['--color-tx', '--color-m1', '--color-m2', '--color-amber', '--color-green', '--color-red', '--color-ask', '--color-blue', '--color-acc-tx'];
/** A word's colour on the list over the material (r13-desk): its `-mat` twin where material.css has one (a colour, a
 *  token, or a token mixed with another), else the word's own. */
const listWord = (a: string, theme: 'light' | 'dark', w: string): number[] => {
  const v = token([mat], a, theme, `${w}-mat`);
  const own = (name: string) => hex(ground(a, theme, name)!);
  if (!v) return own(w);
  const rgb = v.match(/^rgb\((\d+) (\d+) (\d+)\)$/);
  if (rgb) return [+rgb[1], +rgb[2], +rgb[3]];
  const ref = v.match(/^var\((--[\w-]+)\)$/);
  if (ref) return own(ref[1]);
  const mix = v.match(/^color-mix\(in srgb, var\((--[\w-]+)\) (\d+)%, var\((--[\w-]+)\)\)$/);
  if (mix) return over(own(mix[1]), +mix[2] / 100, own(mix[3]));
  throw new Error(`${w}-mat: ${v}`);
};
/** The flat colours each system draws its material in when the window is not in front. */
const FLAT = { light: ['#f3f3f3', '#e8e8e8'], dark: ['#202020', '#2b2b2b'] };

describe("the page's word on the material", () => {
  it('is on only where the shell says it can be and is', () => {
    readMaterial(null);
    expect([material.can, material.on]).toEqual([false, false]);
    readMaterial({ material: 'on' });
    expect([material.can, material.on]).toEqual([false, false]);
    readMaterial({ translucent: true, material: 'on' });
    expect([material.can, material.want, material.on]).toEqual([true, true, true]);
    readMaterial({ translucent: true, material: 'off' });
    expect([material.can, material.want, material.on]).toEqual([true, true, false]);
    readMaterial({ translucent: false, material: 'off' });
    expect([material.can, material.want, material.on]).toEqual([true, false, false]);
  });
});

describe('the translucent tokens', () => {
  for (const theme of ['light', 'dark'] as const) {
    for (const a of ACCENTS) {
      it(`${theme}, ${a}: the list and the sidebar at their fill, every word at 4.5:1 over the flat material`, () => {
        // r13-desk: the list at the thread's fill (55% and 50%), its darkened words; the sidebar as round 12 left it.
        const fills = { '--color-ground-list-mat': theme === 'light' ? 0.55 : 0.5, '--color-ground-side-mat': theme === 'light' ? 0.9 : 0.66 };
        for (const [m, g] of [['--color-ground-list-mat', '--color-ground-list'], ['--color-ground-side-mat', '--color-ground-side']] as const) {
          const t = rgba(token([mat], a, theme, m) ?? '');
          const own = ground(a, theme, g);
          expect(t, `${m} ${theme} ${a}`).not.toBeNull();
          expect(t!.a).toBe(fills[m]);
          expect(t!.c).toEqual(hex(own!));
          for (const flat of FLAT[theme]) {
            const bg = over(t!.c, t!.a, hex(flat));
            for (const w of WORDS) {
              const fg = m === '--color-ground-list-mat' ? listWord(a, theme, w) : hex(ground(a, theme, w)!);
              // Only the words that hold 4.5:1 on today's opaque ground (amber is no word on the sidebar's).
              if (cr(fg, hex(own!)) < 4.5) continue;
              expect(cr(fg, bg), `${w} on ${m} over ${flat}`).toBeGreaterThanOrEqual(4.5);
            }
          }
        }
      });
    }
  }
  it('the thread: its ground, bar, frost and message box at their fills, every word on them at 4.5:1 over the flat material', () => {
    const pct = (b: string, name: string) => Number(prop(b, name)?.match(/ (\d+)%, transparent\)$/)?.[1]) / 100;
    for (const theme of ['light', 'dark'] as const) {
      const b = theme === 'light' ? block(mat, ':root') : block(mat, ":root[data-theme='dark']");
      const detail = hex(ground('teal', theme, '--color-ground-detail')!);
      const dA = pct(b, '--color-ground-detail-mat');
      expect(dA).toBe(theme === 'light' ? 0.55 : 0.5);
      const frost = rgba(prop(b, '--color-frost-mat')!)!;
      const bar = rgba(prop(b, '--color-bar-mat')!)!;
      expect(frost.a).toBe(theme === 'light' ? 0.68 : 0.62);
      expect(bar.a).toBe(theme === 'light' ? 0.72 : 0.58);
      const comp = theme === 'light' ? rgba(prop(b, '--color-comp-mat')!)!.a : pct(b, '--color-comp-mat');
      expect(comp).toBeGreaterThanOrEqual(0.9);
      for (const flat of FLAT[theme]) {
        const pane = over(detail, dA, hex(flat));
        for (const g of [pane, over(frost.c, frost.a, pane), over(bar.c, bar.a, pane)])
          for (const w of WORDS) {
            const fg = hex(ground('teal', theme, w)!);
            if (cr(fg, detail) < 4.5) continue;
            expect(cr(fg, g), `${theme} ${w} over ${flat}`).toBeGreaterThanOrEqual(4.5);
          }
      }
    }
  });
  it("the sidebar's twins: white at 38% and 62% in light, 4% and 7% in dark", () => {
    expect(rgba(prop(block(mat, ':root'), '--color-side-hov-mat')!)).toEqual({ c: [255, 255, 255], a: 0.38 });
    expect(rgba(prop(block(mat, ':root'), '--color-side-sel-mat')!)).toEqual({ c: [255, 255, 255], a: 0.62 });
    expect(rgba(prop(block(mat, ":root[data-theme='dark']"), '--color-side-hov-mat')!)).toEqual({ c: [255, 255, 255], a: 0.04 });
    expect(rgba(prop(block(mat, ":root[data-theme='dark']"), '--color-side-sel-mat')!)).toEqual({ c: [255, 255, 255], a: 0.07 });
  });
  it('every rule that changes a ground waits for the shell: nothing applies with data-material absent', () => {
    const rules = mat.replace(/\/\*[\s\S]*?\*\//g, '').match(/[^{}]+\{[^{}]*\}/g) ?? [];
    for (const r of rules) {
      const sel = r.slice(0, r.indexOf('{')).trim();
      if (/^:root(\[data-(accent|theme)='[a-z]+'\])*$/.test(sel)) expect(r, sel).not.toMatch(/background|border|box-shadow/);
      else expect(sel, sel).toMatch(/data-material='on'/);
    }
    expect(mat).not.toMatch(/(?<!backdrop-)filter:|animation|transition/);
    const blurs = rules.filter(rule => rule.includes('backdrop-filter:'));
    expect(blurs).toHaveLength(2);
    for (const rule of blurs) expect(rule).toMatch(/\.win\.lspeek > \.lst|:not\(\[data-material-sidebar\]\) body :is\(\.dialog,\.sdlg,\.pop/);
  });
});
