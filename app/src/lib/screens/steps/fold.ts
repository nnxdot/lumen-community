// Round 26 (item 12, Sam: "poor animations when clicking stream elements"): what opens under a step or a step group
// (its steps, a thought, an edit's change, a failed step's reason, a long path in full) opens and folds in one short,
// even motion: its height and its opacity, 160 ms, on the app's ease (--ease-out, app.css). Only what is below it
// moves; nothing under reduced motion.
import type { TransitionConfig } from 'svelte/transition';

export const FOLD_MS = 160;

/** cubic-bezier(0.23, 1, 0.32, 1), the app's --ease-out, as a function of time. */
export function easeOut(t: number): number {
  if (t <= 0) return 0;
  if (t >= 1) return 1;
  const [x1, y1, x2, y2] = [0.23, 1, 0.32, 1];
  const bx = (u: number) => 3 * (1 - u) * (1 - u) * u * x1 + 3 * (1 - u) * u * u * x2 + u * u * u;
  const by = (u: number) => 3 * (1 - u) * (1 - u) * u * y1 + 3 * (1 - u) * u * u * y2 + u * u * u;
  // The curve's u for this time, by halving (x rises with u on this curve).
  let lo = 0,
    hi = 1,
    u = t;
  for (let i = 0; i < 24; i++) {
    u = (lo + hi) / 2;
    if (bx(u) < t) lo = u;
    else hi = u;
  }
  return by(u);
}

const reduced = () => typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;

/** A Svelte transition: from nothing to its own height (in), and back (out). */
export function fold(node: Element, { ms = FOLD_MS }: { ms?: number } = {}): TransitionConfig {
  if (reduced() || (typeof document !== 'undefined' && document.documentElement.dataset.effects === 'off')) return { duration: 0 };
  if (typeof document !== 'undefined' && document.documentElement.dataset.lookMotion === 'dissolve')
    return {duration:ms,css:(t)=>'opacity:'+t};
  const cs = getComputedStyle(node);
  const h = parseFloat(cs.height) || 0;
  const n = (v: string) => parseFloat(v) || 0;
  const [pt, pb, mt, mb] = [n(cs.paddingTop), n(cs.paddingBottom), n(cs.marginTop), n(cs.marginBottom)];
  const op = n(cs.opacity) || 1;
  return {
    duration: ms,
    easing: easeOut,
    css: (t) =>
      `overflow:hidden;opacity:${t * op};height:${t * h}px;padding-top:${t * pt}px;padding-bottom:${t * pb}px;margin-top:${t * mt}px;margin-bottom:${t * mb}px;`,
  };
}
