// Round 27 (lane motion, item 80; drawing r27-notes/13-theme-switch.html, Sam's A and D): changing theme in one
// movement, so nothing is ever seen half changed. One View Transition over the whole page per change: the page as it
// was is held as a picture while the change is made, then the new page is shown through a clip that grows.
//   ripple  Light, Dark, Match the system and a look other than Phosphor: a circle of the new page out of the key that
//           was pressed, with a faint ring on its edge (560 ms, cubic-bezier(.2,.75,.25,1)).
//   pixels  to or from a look with pixel icons (Phosphor): the new page in square cells that spread from the pressed
//           card, nearest first with some noise (460 ms, about one step each 28 ms).
//   fade    Match the system following the system (no press): a plain crossfade (240 ms).
// Under reduced motion or Effects off every one is a fade of 120 ms. Where the web view has no View Transitions (an
// older WebKit on a Mac, WebKitGTK before 2.48, an old Android WebView) the colours change in a short fade instead
// (`data-theme-fade`, styles/theme-motion.css). CSS transitions are held while a change is made either way, so no key
// or row is caught drawing its own colours on its own time (part of the flash Sam saw).
import './styles/theme-motion.css';

export type ThemeFx = 'ripple' | 'pixels' | 'fade';

/** The last press on the page (a pointer, or a key on a focused button): where a ripple or the pixels start from. */
let press: { x: number; y: number; t: number } | null = null;
let listening = false;
/** Follows presses from now on: one listener in the capture phase, nothing that runs at rest. */
export function watchPresses() {
  if (listening || typeof document === 'undefined') return;
  listening = true;
  document.addEventListener('pointerdown', (e) => (press = { x: e.clientX, y: e.clientY, t: performance.now() }), { capture: true, passive: true });
  document.addEventListener(
    'keydown',
    (e) => {
      if (e.key !== 'Enter' && e.key !== ' ' && !e.key.startsWith('Arrow')) return;
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body) return;
      const r = el.getBoundingClientRect();
      press = { x: r.left + r.width / 2, y: r.top + r.height / 2, t: performance.now() };
    },
    { capture: true, passive: true },
  );
}
/** Where the person last pressed, when it was within `age` ms (a look may wait for its fonts first). */
export function pressedAt(age = 4000): { x: number; y: number } | null {
  return press && performance.now() - press.t < age ? { x: press.x, y: press.y } : null;
}

/** Reduced motion asked for by the system, or Effects off in Settings: every change is a short fade. */
export function quiet(): boolean {
  if (typeof document === 'undefined') return true;
  if (document.documentElement.getAttribute('data-effects') === 'off') return true;
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

type VT = { ready: Promise<void>; finished: Promise<void>; updateCallbackDone: Promise<void>; skipTransition(): void };
type WithVT = Document & { startViewTransition?: (cb: () => Promise<void> | void) => VT };
/** The page's View Transitions, where the web view has them. */
export const hasViewTransitions = () => typeof document !== 'undefined' && typeof (document as WithVT).startViewTransition === 'function';

/** Pictures taken for checks (`?still=1`) and a page nobody sees change at once. */
const at_once = () =>
  typeof document === 'undefined' || document.visibilityState === 'hidden' || (typeof location !== 'undefined' && /[?&]still=1/.test(location.search));

export const RIPPLE_MS = 560;
export const PIXELS_MS = 460;
export const FADE_MS = 240;
export const QUIET_MS = 120;
const RIPPLE_EASE = 'cubic-bezier(.2,.75,.25,1)';

/** Forces the styles of the change to be worked out now, while transitions are held. */
const settle = () => void getComputedStyle(document.documentElement).color;

let running: VT | null = null;
let fading: ReturnType<typeof setTimeout> | null = null;

/** Answers once the movement playing now (if any) has ended. */
export function themeSettled(): Promise<void> {
  return running ? running.finished.then(() => {}, () => {}) : fading ? new Promise((r) => setTimeout(r, 160)) : Promise.resolve();
}

/** Makes a change of theme or look with motion. `change` puts the new colours on the page (it may wait, briefly);
 *  answers once they are on (the motion may still be playing). */
export async function themeChange(fx: ThemeFx, change: () => void | Promise<void>, o: { from?: { x: number; y: number } | null; ms?: number } = {}): Promise<void> {
  if (typeof document === 'undefined') return void (await change());
  const root = document.documentElement;
  if (at_once()) return void (await change());
  const soft = quiet();
  const kind: ThemeFx = soft ? 'fade' : fx;
  const ms = soft ? QUIET_MS : o.ms ?? (kind === 'ripple' ? RIPPLE_MS : kind === 'pixels' ? PIXELS_MS : FADE_MS);
  if (!hasViewTransitions()) return fadeColours(change, soft ? QUIET_MS : Math.min(ms, FADE_MS));
  // One at a time: a second press while one plays ends that one where it is going.
  running?.skipTransition();
  root.setAttribute('data-theme-vt', kind);
  let ring: HTMLElement | null = null;
  const from = o.from ?? { x: innerWidth / 2, y: innerHeight / 2 };
  const vt = (document as WithVT).startViewTransition!(async () => {
    await change();
    if (kind === 'ripple') ring = ringAt(from);
    settle();
  });
  running = vt;
  const done = () => {
    if (running === vt) {
      running = null;
      root.removeAttribute('data-theme-vt');
    }
    (ring as HTMLElement | null)?.parentElement?.remove();
    stopPixels?.();
  };
  vt.finished.then(done, done);
  vt.ready.catch(() => {});
  // A change that failed fails here too (looks.svelte.ts then puts the look before back), its motion skipped.
  await vt.updateCallbackDone;
  vt.ready.then(
    () => {
      const w = innerWidth;
      const h = innerHeight;
      const R = Math.hypot(Math.max(from.x, w - from.x), Math.max(from.y, h - from.y));
      if (kind === 'ripple') {
        const opt = { duration: ms, easing: RIPPLE_EASE, pseudoElement: '::view-transition-new(root)' };
        root.animate({ clipPath: [`circle(0px at ${from.x}px ${from.y}px)`, `circle(${R}px at ${from.x}px ${from.y}px)`] }, opt);
        ring?.animate({ transform: ['scale(0)', 'scale(1)'], opacity: [1, 0] }, { duration: ms, easing: RIPPLE_EASE });
      } else if (kind === 'pixels') {
        stopPixels = pixels(from, w, h, ms);
        // The steps are drawn by a script: this keeps the transition open for as long as they play.
        root.animate({ opacity: [1, 1] }, { duration: ms + 40, pseudoElement: '::view-transition-group(root)' });
      } else {
        root.animate({ opacity: [0, 1] }, { duration: ms, easing: 'ease-out', pseudoElement: '::view-transition-new(root)' });
        root.animate({ opacity: [1, 0] }, { duration: ms, easing: 'ease-out', pseudoElement: '::view-transition-old(root)' });
      }
    },
    () => done(),
  );
}

/** The ripple's edge: a faint ring in the new accent, over the page. A still box the size of the window is its own part
 *  of the transition (so the circle never clips it), and the ring grows inside it: the transition shows the box's
 *  content live, while the box's own transform would be taken only once. Answers the ring; its box goes with it. */
function ringAt(c: { x: number; y: number }): HTMLElement {
  const R = Math.hypot(Math.max(c.x, innerWidth - c.x), Math.max(c.y, innerHeight - c.y));
  const box = document.createElement('div');
  box.className = 'theme-ring-box';
  box.setAttribute('aria-hidden', 'true');
  const el = document.createElement('div');
  el.className = 'theme-ring';
  el.style.left = `${c.x - R}px`;
  el.style.top = `${c.y - R}px`;
  el.style.width = el.style.height = `${2 * R}px`;
  box.appendChild(el);
  document.body.appendChild(box);
  return el;
}

let stopPixels: (() => void) | null = null;
/** Cells this size, in CSS pixels: Phosphor's own grain at a window's size. */
const CELL = 12;
/** The order the cells come in: nearest the press first, with noise (the drawing's 0.62 and 0.38). */
export function cellOrder(from: { x: number; y: number }, w: number, h: number, cell = CELL, seed = 7): [number, number][] {
  let s = seed;
  const rnd = () => (s = (s * 16807) % 2147483647) / 2147483647;
  const cols = Math.ceil(w / cell);
  const rows = Math.ceil(h / cell);
  const far = Math.hypot(Math.max(from.x, w - from.x), Math.max(from.y, h - from.y)) || 1;
  const cells: [number, number, number][] = [];
  for (let j = 0; j < rows; j++)
    for (let i = 0; i < cols; i++) cells.push([(Math.hypot(i * cell + cell / 2 - from.x, j * cell + cell / 2 - from.y) / far) * 0.62 + rnd() * 0.38, i, j]);
  cells.sort((a, b) => a[0] - b[0]);
  return cells.map((c) => [c[1], c[2]]);
}
/** The first `n` cells as one path, each row's neighbours joined into one rectangle (a few hundred, not thousands). */
export function cellPath(order: [number, number][], n: number, cols: number, rows: number, cell = CELL): string {
  const on = new Uint8Array(cols * rows);
  for (let m = 0; m < n && m < order.length; m++) on[order[m][1] * cols + order[m][0]] = 1;
  let d = '';
  for (let j = 0; j < rows; j++) {
    let i = 0;
    while (i < cols) {
      if (!on[j * cols + i]) {
        i++;
        continue;
      }
      const a = i;
      while (i < cols && on[j * cols + i]) i++;
      d += `M${a * cell} ${j * cell}h${(i - a) * cell}v${cell}h${-(i - a) * cell}z`;
    }
  }
  return d;
}
/** One step of the dissolve each this many ms (the drawing's). */
export const PIXEL_STEP_MS = 28;
/** The dissolve's steps as keyframes of the new page's clip: each step's cells as one path, held until the next
 *  (`steps(1, end)`), the whole page at the end. */
export function pixelFrames(from: { x: number; y: number }, w: number, h: number, ms: number): Keyframe[] {
  const cols = Math.ceil(w / CELL);
  const rows = Math.ceil(h / CELL);
  const order = cellOrder(from, w, h);
  const steps = Math.max(2, Math.round(ms / PIXEL_STEP_MS));
  const frames: Keyframe[] = [{ offset: 0, clipPath: 'inset(50%)', easing: 'steps(1, end)' }];
  for (let k = 1; k < steps; k++) {
    const d = cellPath(order, Math.round((k / steps) * order.length), cols, rows);
    frames.push({ offset: k / steps, clipPath: d ? `path('${d}')` : 'inset(50%)', easing: 'steps(1, end)' });
  }
  frames.push({ offset: 1, clipPath: 'inset(0)' });
  return frames;
}
/** Plays the dissolve on the new page's picture, stepping as the drawing does; answers the way to stop it.
 *  Round 28 (item 102, "super laggy"): it was a `<style>` whose text was written again every step, so every 28 ms the
 *  browser worked out the style of the whole page again (thousands of parts) and the steps came at 40 to 120 ms. Now
 *  the steps are worked out once, before the first, and played as one animation of the new page's picture alone:
 *  nothing else on the page is touched while it plays. */
function pixels(from: { x: number; y: number }, w: number, h: number, ms: number): () => void {
  const a = document.documentElement.animate(pixelFrames(from, w, h, ms), { duration: ms, fill: 'forwards', pseudoElement: '::view-transition-new(root)' });
  return () => {
    a.cancel();
    stopPixels = null;
  };
}

/** No View Transitions: the colours change in a short fade, every part on the same time. */
async function fadeColours(change: () => void | Promise<void>, ms: number) {
  const root = document.documentElement;
  if (fading) clearTimeout(fading);
  root.style.setProperty('--theme-fade', `${ms}ms`);
  root.setAttribute('data-theme-fade', '');
  settle();
  await change();
  fading = setTimeout(() => {
    fading = null;
    root.removeAttribute('data-theme-fade');
    root.style.removeProperty('--theme-fade');
  }, ms + 40);
}
