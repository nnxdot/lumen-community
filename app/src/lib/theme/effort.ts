// Round 28 (lane themes, items 106 and 107; drawing r28-notes/27-effort-themes.html, approved: "I like the effort in
// every theme looks good keep all that"). The effort capsule's colours and the motion inside its fill.
//   - Colours: the theme's effort tokens (effort-1, effort-2, effort-3, effort-word, effort-track, effort-knob). One a
//     theme leaves out is worked out here from its accent: three shades of it (light: lighter, the accent, deeper; dark:
//     dimmer, the accent, brighter), each leaning a little toward a neighbouring hue, and the name on the fill in the
//     theme's text on accent (or its text, or its face, whichever needs the shades moved least), each shade nudged until
//     the name reads at 4.5:1 or better on it. Written on the root as --effort-ramp-* (styles/dark.css reads them).
//   - Fill motion: a theme's `fillMotion`; left out, `pixels` with the oil material (Phosphor and looks made from it),
//     else `sheen` (Next).
import { contrast, parseColour, type Rgba } from './colour';
import type { Theme, ThemeFillMotion } from '../protocol/types-themes';

export type { ThemeFillMotion };
/** The motion a theme gives the effort capsule's fill. */
export const fillMotionOf = (t: Pick<Theme, 'fillMotion' | 'material'>): ThemeFillMotion => t.fillMotion ?? (t.material === 'oil' ? 'pixels' : 'sheen');

/** Next's file gives the effort tokens as these references (the accent, its words): a theme holding the same is one that
 *  left them to the ramp (a theme made from Next carries Next's whole file), so compile.ts writes none of them. */
export const EFFORT_FOLLOWS: Readonly<Record<string, string>> = {
  'effort-1': 'var(--color-acc)',
  'effort-2': 'var(--color-acc)',
  'effort-3': 'var(--color-acc)',
  'effort-word': 'var(--color-acc-on)',
};

export type Rgb = [number, number, number];
const NEED = 4.6;

function hls(c: Rgb): [number, number, number] {
  const [r, g, b] = c.map((x) => x / 255);
  const mx = Math.max(r, g, b);
  const mn = Math.min(r, g, b);
  const l = (mx + mn) / 2;
  if (mx === mn) return [0, l, 0];
  const d = mx - mn;
  const s = l <= 0.5 ? d / (mx + mn) : d / (2 - mx - mn);
  const rc = (mx - r) / d;
  const gc = (mx - g) / d;
  const bc = (mx - b) / d;
  let h = r === mx ? bc - gc : g === mx ? 2 + rc - bc : 4 + gc - rc;
  h = (((h / 6) % 1) + 1) % 1;
  return [h, l, s];
}
function rgbOf(h: number, l: number, s: number): Rgb {
  if (s === 0) return [l * 255, l * 255, l * 255];
  const m2 = l <= 0.5 ? l * (1 + s) : l + s - l * s;
  const m1 = 2 * l - m2;
  const v = (hue: number) => {
    hue = ((hue % 1) + 1) % 1;
    if (hue < 1 / 6) return m1 + (m2 - m1) * hue * 6;
    if (hue < 0.5) return m2;
    if (hue < 2 / 3) return m1 + (m2 - m1) * (2 / 3 - hue) * 6;
    return m1;
  };
  return [v(h + 1 / 3) * 255, v(h) * 255, v(h - 1 / 3) * 255];
}
const clamp = (x: number) => Math.max(0, Math.min(1, x));
const round = (c: Rgb): Rgb => c.map((x) => Math.round(Math.max(0, Math.min(255, x)))) as Rgb;
/** A shade of a colour: its hue turned by `dh` degrees, its lightness moved by `dl`, its saturation times `ks`. */
function shade(c: Rgb, dh: number, dl: number, ks: number): Rgb {
  const [h, l, s] = hls(c);
  return round(rgbOf(h + dh / 360, clamp(l + dl), clamp(s * ks)));
}
const rgba = (c: Rgb): Rgba => [c[0], c[1], c[2], 1];
const ratio = (a: Rgb, b: Rgb) => contrast(rgba(a), rgba(b));
const lum = (c: Rgb) => {
  const f = (x: number) => ((x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
};
/** A shade moved away from the word (deeper under a light word, lighter under a dark one) until the word reads on it. */
function push(c: Rgb, word: Rgb, need = NEED): Rgb {
  const dl = lum(word) > 0.18 ? -0.01 : 0.01;
  for (let i = 0; i < 60 && ratio(c, word) < need; i++) c = shade(c, 0, dl, 1);
  return c;
}
export const hex = (c: Rgb | Rgba) => '#' + [0, 1, 2].map((i) => Math.round(Math.max(0, Math.min(255, c[i]))).toString(16).padStart(2, '0')).join('');

export interface EffortRamp {
  e1: string;
  e2: string;
  e3: string;
  word: string;
  /** The oil's glint in Phosphor's pixels: a lit shade of the middle, still under the word at 4.8:1. */
  glint: string;
}

/** The ramp for an accent: `accOn` the theme's text on its accent, `tx` its text, `pop` its pop-up face. */
export function effortRamp(acc: Rgb, accOn: Rgb, tx: Rgb, pop: Rgb, dark: boolean): EffortRamp {
  const e1 = dark ? shade(acc, -10, -0.1, 0.9) : shade(acc, 8, 0.12, 0.9);
  const e3 = dark ? shade(acc, 10, 0.1, 1.05) : shade(acc, -8, -0.1, 1.05);
  let best: { moved: number; word: Rgb; s: Rgb[] } | null = null;
  for (const w of [accOn, tx, pop]) {
    const s = [e1, acc, e3].map((c) => push(c, w));
    const moved = s.reduce((n, c, i) => n + Math.abs(lum(c) - lum([e1, acc, e3][i])), 0);
    if (!best || moved < best.moved - 0.02) best = { moved, word: w, s };
  }
  const { word, s } = best!;
  return { e1: hex(s[0]), e2: hex(s[1]), e3: hex(s[2]), word: hex(word), glint: hex(glintOf(s[1], word)) };
}
/** The oil's glint for a fill's middle shade and the word on it. */
export const glintOf = (mid: Rgb, word: Rgb): Rgb => push(shade(mid, 4, lum(word) < 0.18 ? 0.14 : -0.06, 1.1), word, 4.8);

/** A colour as the page gives it (a custom property's computed text), on white where it is see-through. */
export function solid(v: string): Rgb | null {
  const c = parseColour(v);
  if (!c) return null;
  const a = c[3];
  return [c[0] * a + 255 * (1 - a), c[1] * a + 255 * (1 - a), c[2] * a + 255 * (1 - a)];
}

const RAMP = ['--effort-ramp-1', '--effort-ramp-2', '--effort-ramp-3', '--effort-ramp-word', '--effort-ramp-glint'] as const;
/** Works the ramp out from the page's own accent, text and face now, and writes it on the root. */
export function putEffortRamp(): EffortRamp | null {
  if (typeof document === 'undefined') return null;
  const root = document.documentElement;
  const cs = getComputedStyle(root);
  const get = (t: string) => solid(cs.getPropertyValue(`--color-${t}`).trim());
  const acc = get('acc');
  const accOn = get('acc-on');
  const tx = get('tx');
  const pop = get('pop');
  if (!acc || !accOn || !tx || !pop) {
    for (const n of RAMP) root.style.removeProperty(n);
    return null;
  }
  const dark = root.getAttribute('data-theme') === 'dark';
  const r = effortRamp(acc, accOn, tx, pop, dark);
  const vals = [r.e1, r.e2, r.e3, r.word, r.glint];
  RAMP.forEach((n, i) => {
    if (root.style.getPropertyValue(n) !== vals[i]) root.style.setProperty(n, vals[i]);
  });
  return r;
}

let users = 0;
let stop: (() => void) | null = null;
const listeners = new Set<() => void>();
/** Keeps the ramp right while something shows it: worked out now, and again when the look, its colours, the mode or
 *  the accent change. Answers the way to let go (the last one to let go stops watching; the ramp stays written). */
export function watchEffortRamp(onChange?: () => void): () => void {
  if (typeof document === 'undefined' || typeof MutationObserver === 'undefined') return () => {};
  if (onChange) listeners.add(onChange);
  if (users++ === 0) {
    let queued = 0;
    const again = () => {
      if (queued) return;
      queued = requestAnimationFrame(() => {
        queued = 0;
        putEffortRamp();
        listeners.forEach((f) => f());
      });
    };
    putEffortRamp();
    const root = document.documentElement;
    const o = new MutationObserver(again);
    o.observe(root, { attributes: true, attributeFilter: ['data-look', 'data-mode', 'data-theme', 'data-accent', 'data-look-fill-motion', 'data-effects'] });
    // The look's own stylesheet (theme/look.ts) changes in place when a theme in use is saved again.
    o.observe(document.head, { childList: true, subtree: true, characterData: true });
    stop = () => {
      o.disconnect();
      if (queued) cancelAnimationFrame(queued);
    };
  }
  return () => {
    if (onChange) listeners.delete(onChange);
    if (--users === 0) {
      stop?.();
      stop = null;
    }
  };
}
