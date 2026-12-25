// The dither background's painter (round 16, lane background; docs/reports/R16-BACKGROUND.md). Loaded only once a
// scene is chosen (start.ts, or the picker in Settings), with dots.css, which makes the panes a veil over the dots and
// puts a second layer under every text.
//
// The dots are drawn once into an image for the window's size, the theme and the choice: one pixel per cell of 3 CSS px
// (snapped to whole device pixels), each the ground or the ink, by an ordered Bayer 8x8 dither of the scene's field.
// The image is the root's background, shown pixelated; nothing is drawn again until the window's size, the theme's
// colours or the choice change (a resize, debounced, and a MutationObserver on the root's attributes and the head's
// stylesheets: events only, no timer or frame at rest). Both inks come from the theme's tokens: the ground
// (--color-ground-detail), and the ground mixed toward the text (--color-tx) by the strength's weight, then 40% toward
// the chosen ink's token, as the drawing (r15-dither/source/shoot.mjs, veilCss) mixes it.
import './dots.css';
import lakeUrl from './lake.jpg';
import { isPicture, readDots, writeDots, type DotsPrefs, type Scene } from './prefs';
import { FIELDS, dither, mix, pictureField, styled, type Field, type RGB } from './scenes';
import { loadOwn } from './store';

/** The ink's weight toward the text, [light, dark], for a drawn scene and for a picture (the drawing's numbers:
 *  layer2() quiet 0.2 / 0.24, a photo 0.28 / 0.3; clear 0.5). */
const WEIGHT = { quiet: { scene: [0.2, 0.24], picture: [0.28, 0.3] }, clear: { scene: [0.5, 0.5], picture: [0.5, 0.5] } } as const;
/** How far the ink then goes toward the chosen token. */
const TINT = 0.4;
/** A cell's side in CSS px. */
export const CELL = 3;
/** The veil and the second layer as dots.css has them, [light, dark], in %: the thread's veil, the list's, the second
 *  layer (the drawing's numbers). The second layer is raised from here only as far as the text needs (layerFor). */
const VEIL = { quiet: { det: [80, 70], lst: [84, 74], layer: [60, 62] }, clear: { det: [64, 56], lst: [68, 60], layer: [66, 66] } } as const;
/** The text tokens that sit on the second layer. */
const TEXT = ['tx', 'm1', 'm2', 'acc-tx', 'amber', 'blue', 'green', 'red'];

let prefs: DotsPrefs = readDots();
let style: HTMLStyleElement | null = null;
let url = '';
let drawn = '';
let seq = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
let watching: (() => void) | null = null;
const pictures = new Map<string, HTMLImageElement>();
/** For the checker and the report: how many images were drawn, the last one's cost and size. */
export const stats = { layer: 0, draws: 0, ms: 0, cells: 0, bytes: 0, width: 0, height: 0 };

// ---------- colours from the theme ----------
let probe: HTMLElement | null = null;
let px: CanvasRenderingContext2D | null = null;
/** A token's colour as sRGB bytes, over `under` when it is translucent. Any CSS colour a theme may give works: the
 *  browser computes it, a 1 px canvas turns it into bytes. */
export function token(name: string, under?: RGB): RGB {
  if (!probe) {
    probe = document.createElement('i');
    probe.hidden = true;
    probe.setAttribute('aria-hidden', 'true');
    probe.className = 'dots-probe';
    document.documentElement.appendChild(probe);
  }
  // Inline and important, so no stylesheet's colour rule (a theme's layer, a forced colour) reads in its place.
  probe.style.setProperty('color', `var(--color-${name}, var(--color-tx))`, 'important');
  const css = getComputedStyle(probe).color;
  if (!px) {
    const c = document.createElement('canvas');
    c.width = c.height = 1;
    px = c.getContext('2d', { willReadFrequently: true })!;
  }
  px.clearRect(0, 0, 1, 1);
  px.fillStyle = under ? `rgb(${under.join(',')})` : '#fff';
  px.fillRect(0, 0, 1, 1);
  px.fillStyle = '#000';
  px.fillStyle = css;
  px.fillRect(0, 0, 1, 1);
  const d = px.getImageData(0, 0, 1, 1).data;
  return [d[0], d[1], d[2]];
}
/** Dark by the theme engine's data-mode when it is there, else by today's data-theme. */
export function isDark() {
  const r = document.documentElement;
  const m = r.getAttribute('data-mode');
  return m ? m === 'dark' : r.getAttribute('data-theme') === 'dark';
}
/** The two inks for a choice under the theme now. */
export function inks(p: DotsPrefs, scene: Scene = p.scene): { paper: RGB; ink: RGB; dark: boolean } {
  const dark = isDark();
  const paper = token('ground-detail');
  const text = token('tx', paper);
  const tint = token(p.ink, paper);
  const w = WEIGHT[p.strength][scene === 'lake' || scene === 'own' ? 'picture' : 'scene'][dark ? 1 : 0];
  return { paper, ink: mix(mix(paper, text, w), tint, TINT), dark };
}

// ---------- text stays readable under any theme ----------
const lum = (c: RGB) => {
  const f = (v: number) => ((v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
};
const lstar = (c: RGB) => {
  const y = lum(c);
  return y > 0.008856 ? 116 * Math.cbrt(y) - 16 : 903.3 * y;
};
/** How far an ink dot under a card may differ from the card's plain ground, in L*: under this the dots are not seen
 *  under text (the checker allows 6). */
const UNSEEN = 5;
const contrast = (a: RGB, b: RGB) => {
  const x = lum(a), y = lum(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
};
/** The second layer's weight (in %) for this theme: the drawing's, raised in steps of 2 until text never sits on
 *  dots. Over the worst ground a card can have (the card over the veil over an ink dot) the dot differs from the
 *  card's plain ground by under 5 L*, and every text token keeps its contrast: one that holds 4.5:1 on the plain
 *  ground keeps 4.5:1 there, and loses at most an eighth. A theme whose text
 *  has no room left gets an opaque second layer: the dots then show only between and around the panes. */
export function layerFor(p: DotsPrefs, dark: boolean, ink: RGB | RGB[]): number {
  // Round 17: a translucent picture has many colours: its darkest and its lightest are the worst a card can lie on.
  const all: RGB[] = Array.isArray(ink[0]) ? (ink as RGB[]) : [ink as RGB];
  const m = dark ? 1 : 0;
  const v = VEIL[p.strength];
  const grounds = [
    [token('ground-detail'), v.det[m]],
    [token('ground-list'), v.lst[m]],
  ] as const;
  const texts = grounds.map(([g]) => TEXT.map((t) => token(t, g)));
  for (let a = v.layer[m]; a < 100; a += 2) {
    const fine = grounds.every(([g, veil], gi) =>
      all.every((ink) => {
        const worst = mix(g, ink, (1 - a / 100) * (1 - veil / 100));
        if (Math.abs(lstar(worst) - lstar(g)) > UNSEEN) return false;
        return texts[gi].every((t) => {
          const c0 = contrast(t, g);
          if (c0 < 4.5) return true;
          return contrast(t, worst) >= Math.min(c0, Math.max(4.5, c0 / 1.125));
        });
      }),
    );
    if (fine) return a;
  }
  return 100;
}

// ---------- pictures ----------
async function picture(scene: 'lake' | 'own', keep = true): Promise<HTMLImageElement | null> {
  const had = pictures.get(scene);
  if (had) return had;
  let src = lakeUrl;
  let blobUrl = '';
  if (scene === 'own') {
    const b = await loadOwn();
    if (!b) return null;
    src = blobUrl = URL.createObjectURL(b);
  }
  const im = new Image();
  im.src = src;
  try {
    await im.decode();
  } catch {
    return null;
  } finally {
    if (blobUrl) URL.revokeObjectURL(blobUrl);
  }
  if (keep) pictures.set(scene, im);
  return im;
}

async function field(scene: Scene, cw: number, ch: number, dark: boolean, keep = true, style = 'lake'): Promise<Field | null> {
  if (scene === 'none') return null;
  if (scene === 'lake' || scene === 'own') {
    const im = await picture(scene, keep);
    return im ? styled(pictureField(im, cw, ch, dark), style) : null;
  }
  return FIELDS[scene];
}

// ---------- See-through (round 17; round 27, Sam's 70: the normal look on a light blur) ----------
// The drawing she picked (r27-notes/18-see-through-4.html, gen18.py, "1. A light blur"): her picture at the back, one
// blur the size of the window over it, and Lumen's normal look on top, its list and page letting the blur through
// (dots.css). The blur is drawn once into the image, here: the picture blurred 10 CSS px, then lifted so no word is
// ever over a dark patch (light: saturate 1.8, contrast .5, brightness 1.6; dark: saturate 1.5, contrast .7,
// brightness .55), as the drawing's CSS filter has it.
/** The blur, in CSS px of the window. */
export const BLUR = 10;
/** The lift after the blur, [saturate, contrast, brightness], [light, dark]. */
const LIFT = [
  [1.8, 0.5, 1.6],
  [1.5, 0.7, 0.55],
] as const;
/** A blur of `blur` canvas px: the canvas's own filter where there is one, else halved again and again and drawn back
 *  up smoothly (Safari before 18). */
function blurDraw(x: CanvasRenderingContext2D, im: CanvasImageSource, dx: number, dy: number, dw: number, dh: number, blur: number) {
  if (blur <= 0) return x.drawImage(im, dx, dy, dw, dh);
  if (typeof (x as { filter?: unknown }).filter === 'string') {
    x.filter = `blur(${blur}px)`;
    x.drawImage(im, dx, dy, dw, dh);
    x.filter = 'none';
    return;
  }
  const k = Math.max(1, blur / 2);
  const c = document.createElement('canvas');
  c.width = Math.max(1, Math.round(dw / k));
  c.height = Math.max(1, Math.round(dh / k));
  const y = c.getContext('2d')!;
  y.imageSmoothingQuality = 'high';
  y.drawImage(im, 0, 0, c.width, c.height);
  x.imageSmoothingQuality = 'high';
  x.drawImage(c, dx, dy, dw, dh);
  c.width = c.height = 0;
}
/** CSS's saturate(), contrast() and brightness(), in that order, on every pixel (each step clamped, as a filter
 *  chain is), so every engine draws the same lift. */
export function lift(d: Uint8ClampedArray, dark: boolean) {
  const [s, c, b] = LIFT[dark ? 1 : 0];
  const m = [0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s, 0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s, 0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s];
  const cl = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
  const step = (v: number) => cl(cl((v - 0.5) * c + 0.5) * b);
  for (let k = 0; k < d.length; k += 4) {
    const r = d[k] / 255, g = d[k + 1] / 255, u = d[k + 2] / 255;
    d[k] = step(cl(m[0] * r + m[1] * g + m[2] * u)) * 255;
    d[k + 1] = step(cl(m[3] * r + m[4] * g + m[5] * u)) * 255;
    d[k + 2] = step(cl(m[6] * r + m[7] * g + m[8] * u)) * 255;
  }
}
/** The list's and the page's grounds over the blur, [light, dark], in % (dots.css holds the same numbers). */
const OVER = { clear: { lst: [60, 58], det: [66, 62] }, quiet: { lst: [70, 68], det: [76, 72] } } as const;
/** The words made one shade stronger on the blur, each moved toward the text's colour: at least by the drawing's
 *  shade (the grey m1 a third of the way, nearly half in dark; m2 as far as m1 is; the state colours a quarter), and
 *  further where this theme over this picture needs it, until it holds `aim` over the blur's darkest and lightest
 *  spots under the list's and the page's grounds. Every token the app writes words in on the list or the page is
 *  here (a theme that has no such token is left alone); the accent's words sit on tinted keys, so they aim higher. */
const WORDS: { t: string; floor: readonly [number, number]; aim: number }[] = [
  { t: 'm1', floor: [0.35, 0.48], aim: 4.6 },
  { t: 'm2', floor: [0.35, 0.48], aim: 4.6 },
  ...['green', 'amber', 'red', 'blue'].map((t) => ({ t, floor: [0.25, 0.25] as const, aim: 4.6 })),
  ...['ask', 'amberlab', 'bot', 'needtx', 'chgtx', 'revtx', 'edited', 'lv-plan', 'lv-edit', 'lv-auto', 'lv-full'].map((t) => ({ t, floor: [0, 0] as const, aim: 4.6 })),
  { t: 'acc-tx', floor: [0, 0], aim: 4.9 },
  { t: 'work', floor: [0, 0], aim: 4.9 },
];
/** Whether the theme has this token at all. */
function has(t: string) {
  return getComputedStyle(document.documentElement).getPropertyValue(`--color-${t}`).trim() !== '';
}
/** The stronger words for this theme over this blur, as CSS for the body (see dots.css; this wins over its own
 *  fallback there). A word that is under 4.5:1 on the theme's plain grounds keeps the contrast it has there. Last, how far an
 *  agent's name (its own colour, made to hold 4.6:1 on the plain grounds by faces.ts) goes toward the text: as far as
 *  a grey that only just holds 4.6:1 on the page must go, a little further for the hue (--dots-nw, dots.css). */
export function strongerWords(p: DotsPrefs, dark: boolean, ink: RGB[]): string {
  const m = dark ? 1 : 0;
  const o = OVER[p.strength];
  const gl = token('ground-list'), gd = token('ground-detail');
  const worst = ink.flatMap((c) => [mix(gl, c, 1 - o.lst[m] / 100), mix(gd, c, 1 - o.det[m] / 100)]);
  const tx = token('tx', gd);
  // The accent's words also sit on the accent's soft fills (a chosen key, a place: the accent at --duo-on over the
  // ground), so they hold over those too.
  const duo = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--duo-on')) || 16;
  const acc = token('acc', gd);
  const tinted = [...worst, ...worst.map((g) => mix(g, acc, duo / 100))];
  const holds = (c: RGB, aim: number, on = worst) => on.every((g) => contrast(c, g) >= aim);
  const out: string[] = [];
  for (const { t, floor, aim: want } of WORDS) {
    if (!has(t)) continue;
    const base = token(t, gd);
    let w = floor[m];
    // m2 goes at least as far as m1 is (the drawing: m2 takes m1's colour).
    if (t === 'm2') {
      const c1 = Math.min(contrast(token('m1', gd), gd), contrast(token('m1', gl), gl));
      while (w < 0.9 && contrast(mix(base, tx, w), gd) < c1) w += 0.02;
    }
    // A word the theme already draws under 4.5:1 on its plain grounds holds what it has there, no less.
    const plain = Math.min(contrast(base, gd), contrast(base, gl));
    const aim = plain >= 4.5 ? want : plain;
    const on = t === 'acc-tx' || t === 'work' ? tinted : worst;
    while (w < 0.9 && !holds(mix(base, tx, w), aim, on)) w += 0.02;
    const c = mix(base, tx, w);
    out.push(`--color-${t}:rgb(${c.join(',')})`);
  }
  // A grey that only just holds 4.6:1 on the page, as a name may.
  let g = 0;
  while (g < 1 && contrast(mix(gd, tx, g), gd) < 4.6) g += 0.01;
  const edge = mix(gd, tx, g);
  let n = 0;
  while (n < 0.9 && !holds(mix(edge, tx, n), 5)) n += 0.02;
  out.push(`--dots-nw:${Math.round(n * 100)}%`);
  return out.join(';');
}
/** The blur's darkest and lightest colours. */
function extremesOf(d: Uint8ClampedArray, paper: RGB): RGB[] {
  let lo: RGB = paper, hi: RGB = paper, l0 = Infinity, l1 = -Infinity;
  for (let k = 0; k < d.length; k += 4) {
    const l = 0.2126 * d[k] * d[k] + 0.7152 * d[k + 1] * d[k + 1] + 0.0722 * d[k + 2] * d[k + 2];
    if (l < l0) (l0 = l), (lo = [d[k], d[k + 1], d[k + 2]]);
    if (l > l1) (l1 = l), (hi = [d[k], d[k + 1], d[k + 2]]);
  }
  return [lo, hi];
}
/** The picture, cover-cropped into a w x h canvas, blurred by `blur` canvas px and lifted for the mode. It is drawn
 *  past the canvas's edges by three blurs, so its edges blur into the picture, not into the ground. */
async function softPicture(scene: 'lake' | 'own', w: number, h: number, dark: boolean, paper: RGB, blur: number, keep = true) {
  const im = await picture(scene, keep);
  if (!im) return null;
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const x = c.getContext('2d', { willReadFrequently: true })!;
  x.fillStyle = `rgb(${paper.join(',')})`;
  x.fillRect(0, 0, w, h);
  const pad = blur * 3;
  const sc = Math.max((w + 2 * pad) / im.width, (h + 2 * pad) / im.height);
  blurDraw(x, im, (w - im.width * sc) / 2, (h - im.height * sc) / 2, im.width * sc, im.height * sc, blur);
  const px = x.getImageData(0, 0, w, h);
  lift(px.data, dark);
  x.putImageData(px, 0, 0);
  return { canvas: c, extremes: extremesOf(px.data, paper) };
}

// ---------- the window's image ----------
function size() {
  const r = document.documentElement;
  const dpr = window.devicePixelRatio || 1;
  const cell = Math.max(1, Math.round(CELL * dpr)) / dpr;
  const w = r.clientWidth || innerWidth;
  const h = r.clientHeight || innerHeight;
  return { cell, cw: Math.ceil(w / cell), ch: Math.ceil(h / cell) };
}

function off() {
  seq++;
  clearTimeout(timer);
  document.documentElement.removeAttribute('data-dots');
  document.documentElement.removeAttribute('data-dots-style');
  if (style) style.textContent = '';
  if (url) URL.revokeObjectURL(url);
  url = drawn = '';
  pictures.clear();
  watching?.();
  watching = null;
}

async function drawSoft(p: DotsPrefs, force: boolean) {
  const r = document.documentElement;
  const W = r.clientWidth || innerWidth, H = r.clientHeight || innerHeight;
  // At most 1,920 px on the long side: the picture is soft, so more pixels would only cost memory.
  const k = Math.min(1, 1920 / Math.max(W, H)) * Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.max(1, Math.round(W * k)), h = Math.max(1, Math.round(H * k));
  const dark = isDark();
  const paper = token('ground-detail');
  // The words' strength depends on the theme's word colours and grounds and the chosen strength too.
  const words = WORDS.map((x) => token(x.t)).join(';') + token('tx') + token('ground-list');
  const key = `${p.scene}|translucent|${p.strength}|${w}x${h}|${paper}|${dark}|blur${BLUR}|${words}`;
  if (!force && key === drawn) return;
  const my = ++seq;
  const t0 = performance.now();
  const out = await softPicture(p.scene as 'lake' | 'own', w, h, dark, paper, BLUR * (w / W));
  if (my !== seq) return;
  if (!out) return off();
  // Round 27 (Sam's 70): no second layer; the normal look's own grounds let the blur through (dots.css), its words a
  // shade stronger.
  const strong = strongerWords(p, dark, out.extremes);
  const blob = await new Promise<Blob | null>((res) => out.canvas.toBlob(res, 'image/jpeg', 0.9));
  out.canvas.width = out.canvas.height = 0;
  if (!blob || my !== seq) return;
  await show(my, blob, W, H, 0, 'translucent', key, t0, w, h, `:root[data-dots][data-dots][data-dots-style='translucent'] body{${strong}}`);
}

/** The image on the root, once it decodes. */
async function show(my: number, blob: Blob, bw: number, bh: number, layer: number, kind: string, key: string, t0: number, cw: number, ch: number, more = '') {
  const next = URL.createObjectURL(blob);
  const im = new Image();
  im.src = next;
  try {
    await im.decode();
  } catch {
    /* shown as soon as it decodes */
  }
  if (my !== seq) return URL.revokeObjectURL(next);
  if (!style) {
    style = document.createElement('style');
    style.id = 'lumen-dots';
    document.head.appendChild(style);
  }
  style.textContent = `:root[data-dots]{background-image:url("${next}");background-size:${bw}px ${bh}px}:root[data-dots][data-dots][data-dots]{--dots-l:${layer}%}${more}`;
  document.documentElement.setAttribute('data-dots', prefs.strength);
  document.documentElement.setAttribute('data-dots-style', kind);
  if (url) URL.revokeObjectURL(url);
  url = next;
  drawn = key;
  Object.assign(stats, { layer, draws: stats.draws + 1, ms: Math.round(performance.now() - t0), cells: cw * ch, bytes: blob.size, width: cw, height: ch });
}

async function draw(force = false) {
  const p = prefs;
  if (p.scene === 'none') return off();
  if (isPicture(p.scene) && p.style === 'translucent') return drawSoft(p, force);
  const { cell, cw, ch } = size();
  const { paper, ink, dark } = inks(p);
  const layer = layerFor(p, dark, ink);
  const key = `${p.scene}|${p.style}|${p.strength}|${p.ink}|${cw}x${ch}@${cell}|${paper}|${ink}|${dark}|${layer}`;
  if (!force && key === drawn) return;
  const my = ++seq;
  const f = await field(p.scene, cw, ch, dark, true, p.style);
  if (my !== seq) return;
  // A scene with nothing to draw (Your picture with none kept): the plain look.
  if (!f) return off();
  const t0 = performance.now();
  const c = document.createElement('canvas');
  c.width = cw;
  c.height = ch;
  c.getContext('2d')!.putImageData(dither(cw, ch, f, ink, paper), 0, 0);
  const blob = await new Promise<Blob | null>((res) => c.toBlob(res, 'image/png'));
  c.width = c.height = 0;
  if (!blob || my !== seq) return;
  await show(my, blob, cw * cell, ch * cell, layer, 'dots', key, t0, cw, ch);
}

function schedule(ms: number) {
  clearTimeout(timer);
  timer = setTimeout(() => void draw(), ms);
}

/** The root's attributes (the theme, the mode, the accent, a theme's tokens put on its style) and the head's
 *  stylesheets (a theme's layer): a change there may change the inks. Events only. */
export function watchColours(cb: () => void): () => void {
  const mo = new MutationObserver((ms) => {
    if (ms.every((m) => m.attributeName === 'data-dots' || m.attributeName === 'data-dots-style' || m.target === style || m.target.parentNode === style)) return;
    cb();
  });
  mo.observe(document.documentElement, { attributes: true });
  mo.observe(document.head, { childList: true, subtree: true, characterData: true });
  return () => mo.disconnect();
}

function watch() {
  if (watching) return;
  const offColours = watchColours(() => schedule(0));
  const resize = () => schedule(160);
  addEventListener('resize', resize);
  watching = () => {
    offColours();
    removeEventListener('resize', resize);
  };
}

/** Show a choice (start.ts at start, the picker as it changes). `fresh` drops a picture kept decoded (a new one of
 *  the person's own). */
export function showDots(p: DotsPrefs, fresh = false) {
  const scene = prefs.scene;
  prefs = p;
  if (fresh || scene !== p.scene) pictures.clear();
  if (p.scene === 'none') return off();
  watch();
  void draw(fresh);
}

/** The person chose: kept on this device and shown at once. */
export function chooseDots(p: DotsPrefs, fresh = false) {
  writeDots(p);
  showDots(p, fresh);
}

/** A small live picture of a scene for the picker, in the theme's inks now; false when there is nothing to draw. */
export async function thumb(c: HTMLCanvasElement, scene: Scene, p: DotsPrefs): Promise<boolean> {
  const { paper, ink, dark } = inks({ ...p, strength: 'clear' }, scene);
  if (isPicture(scene) && p.style === 'translucent') {
    // The tile is a small window: its blur in proportion to the window's.
    const out = await softPicture(scene as 'lake' | 'own', c.width * 2, c.height * 2, dark, paper, (BLUR * c.width * 2) / Math.max(320, innerWidth), false);
    if (!out) return false;
    c.getContext('2d')!.drawImage(out.canvas, 0, 0, c.width, c.height);
    out.canvas.width = out.canvas.height = 0;
    return true;
  }
  const f = await field(scene, c.width, c.height, dark, false, isPicture(scene) ? p.style : 'lake');
  if (!f) return false;
  c.getContext('2d')!.putImageData(dither(c.width, c.height, f, ink, paper), 0, 0);
  return true;
}

(window as unknown as { __lumenDots?: unknown }).__lumenDots = { stats, prefs: () => prefs, drawn: () => drawn, redraw: () => draw(true), choose: chooseDots };
