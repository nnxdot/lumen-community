// Round 28 (lane themes, item 107; drawing r28-notes/27-effort-themes.html): the motions inside the effort capsule's
// fill that are drawn on a canvas: grain (a fine film grain that ticks over), sparkle (small glints that come and go,
// more of them higher up) and pixels (Phosphor's: square dithered pixels in the fill's shades that shimmer like oil,
// with scanlines, about 15 steps a second like an old screen). Sheen and drift are CSS (r27-picker.css). Every colour
// is the theme's, read from the capsule's tokens. Livelier the higher the level. Reduced motion or Effects off: still
// (pixels keep their pattern, the others draw nothing). Runs only while the capsule is on the page.
import { glintOf, solid, type Rgb } from '../../theme/effort';

export type CanvasMotion = 'grain' | 'sparkle' | 'pixels';
export const CANVAS_MOTIONS: readonly string[] = ['grain', 'sparkle', 'pixels'];

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
/** A cell of Phosphor's pixels, in CSS pixels. */
const PX = 3;

/** The shade (0 start, 1 middle, 2 end, 3 the oil's glint) of pixel `i, j` of a `cols`-wide fill at time `t`. */
export function pixelShade(i: number, j: number, cols: number, t: number): number {
  const o = (Math.sin(i * 0.23 + t + 1.8 * Math.sin(j * 0.55 + t * 0.6)) + Math.sin(i * 0.085 - t * 0.7 + j * 0.8)) / 2;
  const b = BAYER[(j & 3) * 4 + (i & 3)] / 16;
  if (o > 0.62 && b < (o - 0.62) * 1.6) return 3;
  return Math.round(Math.max(0, Math.min(2, (i / cols) * 2.1 + o * 0.55 + (b - 0.5) * 0.9)));
}

interface Colours {
  e: Rgb[];
  word: Rgb;
  light: Rgb;
  dark: Rgb;
}
function colours(el: HTMLElement): Colours | null {
  const cs = getComputedStyle(el);
  const get = (n: string) => solid(cs.getPropertyValue(n).trim());
  const e = ['--color-effort-1', '--color-effort-2', '--color-effort-3'].map(get);
  const word = get('--color-effort-word');
  const light = get('--color-on-fill');
  const dark = get('--color-shade');
  if (e.some((c) => !c) || !word || !light || !dark) return null;
  return { e: [...(e as Rgb[]), glintOf(e[1]!, word)], word, light, dark };
}

const quietNow = (mq: MediaQueryList | null) => document.documentElement.getAttribute('data-effects') === 'off' || !!mq?.matches;

/** Draws `motion` on `cv` (inside the capsule `cap`) until stopped. `state()`: the level, 0 to 1 (−1 for Auto), and how
 *  far across the capsule the fill reaches (0 to 1). */
export function runFillMotion(cap: HTMLElement, cv: HTMLCanvasElement, motion: CanvasMotion, state: () => { lv: number; f: number }): { stop(): void; recolour(): void } {
  const g = cv.getContext('2d');
  if (!g) return { stop() {}, recolour() {} };
  const mq = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;
  let c = colours(cap);
  let w = 0;
  let h = 0;
  let cols = 0;
  let rows = 0;
  let img: ImageData | null = null;
  let t = Math.random() * 9;
  let last = performance.now();
  let drawnAt = -1;
  let still = false;
  let parts: { x: number; y: number; l: number }[] = [];
  let noise: HTMLCanvasElement[] = [];
  let raf = 0;
  const size = () => {
    const W = cap.clientWidth;
    const H = cap.clientHeight;
    if (W === w && H === h) return;
    w = W;
    h = H;
    const dpr = devicePixelRatio || 1;
    if (motion === 'pixels') {
      cols = Math.ceil(w / PX);
      rows = Math.ceil(h / PX);
      cv.width = cols;
      cv.height = rows;
      cv.style.width = `${cols * PX}px`;
      cv.style.height = `${rows * PX}px`;
      img = g.createImageData(cols, rows);
    } else {
      cv.width = Math.round(w * dpr);
      cv.height = Math.round(h * dpr);
      cv.style.width = `${w}px`;
      cv.style.height = `${h}px`;
    }
    drawnAt = -1;
  };
  const makeNoise = () => {
    if (!c) return;
    noise = Array.from({ length: 4 }, () => {
      const n = document.createElement('canvas');
      n.width = 160;
      n.height = 64;
      const ng = n.getContext('2d')!;
      const im = ng.createImageData(160, 64);
      for (let p = 0; p < im.data.length; p += 4) {
        const v = Math.random() < 0.5 ? c!.light : c!.dark;
        im.data[p] = v[0];
        im.data[p + 1] = v[1];
        im.data[p + 2] = v[2];
        im.data[p + 3] = Math.random() * 46;
      }
      ng.putImageData(im, 0, 0);
      return n;
    });
  };
  const pixels = () => {
    if (!img || !c) return;
    const d = img.data;
    const tt = t * 2.2;
    for (let j = 0; j < rows; j++)
      for (let i = 0; i < cols; i++) {
        const k = pixelShade(i, j, cols, tt);
        const col = c.e[k];
        const s = j & 1 ? 0.93 : 1;
        const p = (j * cols + i) * 4;
        d[p] = col[0] * s;
        d[p + 1] = col[1] * s;
        d[p + 2] = col[2] * s;
        d[p + 3] = 255;
      }
    g.putImageData(img, 0, 0);
  };
  const grain = () => {
    if (!noise.length) makeNoise();
    if (!noise.length) return;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, cv.width, cv.height);
    const n = noise[(Math.random() * noise.length) | 0];
    const ox = (Math.random() * 160) | 0;
    const oy = (Math.random() * 64) | 0;
    g.fillStyle = g.createPattern(n, 'repeat')!;
    g.translate(-ox, -oy);
    g.fillRect(ox, oy, cv.width, cv.height);
    g.setTransform(1, 0, 0, 1, 0, 0);
  };
  const sparkle = (lv: number, end: number) => {
    if (!c) return;
    const dpr = cv.width / Math.max(1, w);
    g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.clearRect(0, 0, w, h);
    if (lv >= 0 && Math.random() < 0.015 + 0.12 * lv) {
      // A glint never lands on the word: keep it left of where the word starts (with room for its arms).
      const word = cap.querySelector('.mcword')?.getBoundingClientRect();
      const left = word && word.width ? word.left - cv.getBoundingClientRect().left - 6 : end;
      const room = Math.min(end, left) - 16;
      if (room > 0) parts.push({ x: 8 + Math.random() * room, y: 5 + Math.random() * (h - 10), l: 1 });
    }
    g.strokeStyle = `rgb(${c.word.join(' ')})`;
    g.lineWidth = 1;
    parts = parts.filter((p) => (p.l -= 0.022) > 0);
    for (const p of parts) {
      const r = 1 + 3.2 * Math.sin(p.l * Math.PI);
      g.globalAlpha = Math.min(1, Math.sin(p.l * Math.PI) * 1.1);
      g.beginPath();
      g.moveTo(p.x - r, p.y);
      g.lineTo(p.x + r, p.y);
      g.moveTo(p.x, p.y - r);
      g.lineTo(p.x, p.y + r);
      g.stroke();
    }
    g.globalAlpha = 1;
  };
  const frame = (now: number) => {
    raf = requestAnimationFrame(frame);
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    size();
    if (!w || !c) return;
    if (quietNow(mq)) {
      if (!still) {
        still = true;
        parts = [];
        if (motion === 'pixels') pixels();
        else g.clearRect(0, 0, cv.width, cv.height);
      }
      return;
    }
    still = false;
    const { lv, f } = state();
    t += dt * (lv < 0 ? 0.3 : 0.5 + 0.88 * lv);
    if (motion === 'pixels') {
      if (t - drawnAt < 0.066 && drawnAt >= 0) return;
      drawnAt = t;
      pixels();
    } else if (motion === 'grain') {
      if (t - drawnAt < 0.06 && drawnAt >= 0) return;
      drawnAt = t;
      grain();
    } else {
      sparkle(lv, 13 + (w - 26) * f);
    }
  };
  raf = requestAnimationFrame(frame);
  return {
    stop: () => cancelAnimationFrame(raf),
    recolour: () => {
      c = colours(cap);
      noise = [];
      drawnAt = -1;
      still = false;
    },
  };
}
