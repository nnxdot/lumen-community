// Round 28 (item 100, her pick B and its loop in r28-notes/20-end-strips.html): how a row comes and goes in the end
// card. A row that is done lifts off the card (8 px right, 10 px up, a touch larger, its own shadow), then drifts off
// up and right as it fades, while its place closes and the rows under it move up; a new row opens into its place. The
// drawing's loop runs each step in about 0.3 s. Transform and opacity on the row, height on its place only.
// Reduced motion, Effects off and a still page (checks' `?still=1`): no float, just gone (and just there).
import type { TransitionConfig } from 'svelte/transition';
import { easeOut } from '../steps/fold';
import { motionOff } from '../../motion/lift';

export const LIFT_MS = 170;
export const FLOAT_MS = 560;
export const JOIN_MS = 260;

/** Until this time no row moves: the card was just drawn for a thread (opened, or another one chosen). */
let quietUntil = 0;
export const hush = (ms = 350) => {
  quietUntil = performance.now() + ms;
};

const still = () => motionOff() || (typeof location !== 'undefined' && /[?&]still=1\b/.test(location.search)) || performance.now() < quietUntil;
const easeIn = (t: number) => t * t * t;
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

/** Out: the done row lifts off and floats away; its place closes behind it. */
export function float(node: Element): TransitionConfig {
  if (still()) return { duration: 0 };
  const h = (node as HTMLElement).offsetHeight;
  const lift = LIFT_MS / FLOAT_MS;
  // `t` runs from 1 to 0 on the way out; `u` is the time gone, 0 to 1.
  return {
    duration: FLOAT_MS,
    css: (_t, u) => {
      let x: number, y: number, s: number, o: number;
      if (u < lift) {
        const k = easeOut(u / lift);
        [x, y, s, o] = [mix(0, 8, k), mix(0, -10, k), mix(1, 1.02, k), 1];
      } else {
        const k = (u - lift) / (1 - lift);
        const e = easeOut(k);
        [x, y, s, o] = [mix(8, 26, e), mix(-10, -26, e), mix(1.02, 0.96, e), 1 - easeIn(Math.min(1, k * 1.1))];
      }
      const c = u < lift ? 0 : easeOut(Math.min(1, (u - lift) / 0.6 / (1 - lift)));
      return `height:${(h * (1 - c)).toFixed(2)}px;transform:translate(${x.toFixed(2)}px,${y.toFixed(2)}px) scale(${s.toFixed(4)});opacity:${o.toFixed(3)};`;
    },
  };
}

/** In: a new row opens into the card, its words settling in from a little above. */
export function join(node: Element): TransitionConfig {
  if (still()) return { duration: 0 };
  const h = (node as HTMLElement).offsetHeight;
  return {
    duration: JOIN_MS,
    easing: easeOut,
    css: (t) => `height:${(h * t).toFixed(2)}px;opacity:${t.toFixed(3)};transform:translateY(${((1 - t) * -6).toFixed(2)}px);`,
  };
}

/** The row's place is marked once it starts to leave, so it draws as a card of its own above the rest. */
export function leaving(ev: Event) {
  (ev.currentTarget as HTMLElement).classList.add('lv');
}
