// Round 28 (item 108; drawings r28-notes/28-side-by-side-bar.html, way B, and 24-side-by-side.html): Side by Side
// moves instead of snapping. A column coming in rises from below as the others make room for it (its share of the
// row grows from nothing), and one taken out sinks and gives its room back; its tab grows out of the + and shrinks
// back into it. Columns and tabs that change places slide there (FLIP, by transform alone). The drawing's 520 ms on
// cubic-bezier(.22,1,.36,1) for the columns, 400 ms for the tabs; the app's --ease-out is the same curve. Under
// Reduce motion and Effects off nothing slides or grows: each fades in and out in 120 ms (motion/lift.ts's motionOff).
import type { TransitionConfig } from 'svelte/transition';
import type { AnimationConfig } from 'svelte/animate';
import { motionOff } from '../../motion/lift';

/** The app's --ease-out, cubic-bezier(.23,1,.32,1), as a function (Newton's method on the curve's x). */
export function easeOut(t: number): number {
  const x1 = 0.23,
    y1 = 1,
    x2 = 0.32,
    y2 = 1;
  const bx = (u: number) => 3 * x1 * u * (1 - u) ** 2 + 3 * x2 * u * u * (1 - u) + u ** 3;
  const by = (u: number) => 3 * y1 * u * (1 - u) ** 2 + 3 * y2 * u * u * (1 - u) + u ** 3;
  let u = t;
  for (let i = 0; i < 6; i++) {
    const d = 3 * x1 * (1 - u) ** 2 + 6 * (x2 - x1) * u * (1 - u) + 3 * (1 - x2) * u * u;
    if (Math.abs(d) < 1e-6) break;
    u -= (bx(u) - t) / d;
    u = Math.min(1, Math.max(0, u));
  }
  return by(u);
}
const easeIn = (t: number) => t * t * t;
const fade = (): TransitionConfig => ({ duration: 120, css: (t) => `opacity: ${t}` });
/** Pictures and checkers (`?still=1`) see each state at rest. */
const still = () => typeof location !== 'undefined' && /[?&]still=1/.test(location.search);

/** A column coming in: it rises 28 px from below and fades in while its share of the row grows from nothing. In the
 *  two by two grid it only rises and fades. */
export function colIn(node: HTMLElement): TransitionConfig {
  if (still()) return { duration: 0 };
  if (motionOff()) return fade();
  const row = !node.parentElement?.classList.contains('grid');
  return { duration: 520, easing: easeOut, css: (t) => `${row ? `flex-grow: ${t};` : ''} opacity: ${Math.min(1, t * 1.6)}; transform: translateY(${(1 - t) * 28}px)` };
}
/** A column taken out: it sinks and fades as it gives its room back, quicker than it came. */
export function colOut(node: HTMLElement): TransitionConfig {
  if (still()) return { duration: 0 };
  if (motionOff()) return fade();
  const row = !node.parentElement?.classList.contains('grid');
  return { duration: 300, easing: easeIn, css: (t) => `${row ? `flex-grow: ${t};` : ''} opacity: ${t}; transform: translateY(${(1 - t) * 20}px); pointer-events: none` };
}

/** A tab growing out of the + (and back into it): its width from nothing, the tab fading in after it starts. */
export function tabIn(node: HTMLElement): TransitionConfig {
  if (still()) return { duration: 0 };
  if (motionOff()) return fade();
  const w = node.getBoundingClientRect().width || 160;
  return { duration: 400, easing: easeOut, css: (t) => `max-width: ${t * w}px; opacity: ${Math.max(0, t * 1.4 - 0.2)}; overflow: clip` };
}
export function tabOut(node: HTMLElement): TransitionConfig {
  if (still()) return { duration: 0 };
  if (motionOff()) return fade();
  const w = node.getBoundingClientRect().width || 160;
  return { duration: 220, easing: easeIn, css: (t) => `max-width: ${t * w}px; opacity: ${t}; overflow: clip; pointer-events: none` };
}

/** Tabs changing places slide along the bar; the one being dragged follows the pointer instead. */
export function tabSlide(node: HTMLElement, { from, to }: { from: DOMRect; to: DOMRect }): AnimationConfig {
  if (still() || motionOff() || node.classList.contains('drag')) return { duration: 0 };
  const dx = from.left - to.left;
  if (!dx) return { duration: 0 };
  return { duration: 260, easing: easeOut, css: (t: number) => `transform: translateX(${(1 - t) * dx}px)` };
}

/** Where each column is now, by its thread. */
export function colRects(grid: HTMLElement | undefined): Map<string, DOMRect> {
  const out = new Map<string, DOMRect>();
  if (!grid) return out;
  for (const c of grid.querySelectorAll<HTMLElement>(':scope > .sbc[data-col]')) out.set(c.dataset.col!, c.getBoundingClientRect());
  return out;
}

const sliding = new WeakMap<HTMLElement, Animation>();
/** The columns that changed places slide from where they were (by transform alone, so nothing inside is laid out
 *  again; a column that also changed size keeps its new size and slides by its left edge). */
export function slideCols(grid: HTMLElement | undefined, before: Map<string, DOMRect>) {
  if (!grid || still() || motionOff()) return;
  for (const c of grid.querySelectorAll<HTMLElement>(':scope > .sbc[data-col]')) {
    const a = before.get(c.dataset.col!);
    if (!a) continue;
    sliding.get(c)?.cancel();
    const b = c.getBoundingClientRect();
    const dx = a.left - b.left,
      dy = a.top - b.top;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
    const anim = c.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], { duration: 420, easing: 'cubic-bezier(.23,1,.32,1)' });
    sliding.set(c, anim);
  }
}
