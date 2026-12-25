// The working effects' setting (POLISH.md 79): Off, Calm or Full, Calm by default. A preference of the device, kept as
// the accent is (accent.ts): in the browser's storage, read before the first paint by static/accent.js, and on a
// computer with a shell in the shell's own settings too, which win when they differ.
//
// What each does (the words are screens/settings/words-effects-settings.ts):
//   off   nothing moves for effect; the working signs are still edges in the accent (amber for a request).
//   calm  one working effect per screen: the beam round the composer while the agent works, or the slow amber pulse
//         round a request that waits for you (the request wins).
//   full  the beam longer and brighter, a line along a working row's lower edge, and the working words shimmer (77).
// Reduced motion is Off whatever is chosen.
//
// One store (`effects`) and one attribute on the root, `data-effects`, holding what is in force now (off, calm or full),
// so styles follow it with no script: `:root[data-effects='full'] .x { ... }`.
import { followHidden } from './ui/beam-budget.svelte';
import type { Shell } from './shell/types';
// The beam's, the pill's and the shimmer's styles: with the first page, since a working thread can be the first thing
// shown (they are small and do nothing at rest).
import './styles/effects.css';

export const EFFECTS = ['off', 'calm', 'full'] as const;
export type Effects = (typeof EFFECTS)[number];
const KEY = 'lumen.effects';

export const isEffects = (e: unknown): e is Effects => typeof e === 'string' && (EFFECTS as readonly string[]).includes(e);

function kept(): Effects {
  try {
    const e = localStorage.getItem(KEY);
    return isEffects(e) ? e : 'calm';
  } catch {
    return 'calm';
  }
}

class EffectsState {
  /** What the person chose (Calm until they choose). */
  chosen = $state<Effects>('calm');
  /** The system asks for reduced motion. */
  reduce = $state(false);
  /** What is in force now: Off under reduced motion, else the choice. */
  get now(): Effects {
    return this.reduce ? 'off' : this.chosen;
  }
  /** Anything moves for effect. */
  get moves(): boolean {
    return this.now !== 'off';
  }
}
export const effects = new EffectsState();

/** Puts what is in force on the root. */
function mark() {
  if (typeof document === 'undefined') return;
  document.documentElement.setAttribute('data-effects', effects.now);
}

let started = false;
/** At start: the kept choice and the system's reduced motion, followed when it changes (an event, never a timer). */
export function startEffects() {
  if (started || typeof window === 'undefined') return;
  started = true;
  followHidden();
  effects.chosen = kept();
  const mq = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;
  effects.reduce = !!mq?.matches;
  mq?.addEventListener?.('change', (e) => {
    effects.reduce = e.matches;
    mark();
  });
  mark();
}

/** Puts a choice on the page and keeps it in the browser's storage. */
export function applyEffects(e: Effects) {
  effects.chosen = e;
  mark();
  try {
    if (e === 'calm') localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, e);
  } catch {
    /* storage refused (a private window): the page still follows it */
  }
}

/** At start, on a computer: the shell's kept choice wins over the browser's copy. */
export async function effectsFromShell(shell: Shell | undefined): Promise<Effects> {
  startEffects();
  const p = shell ? await shell.prefs().catch(() => null) : null;
  if (p && isEffects(p.effects) && p.effects !== effects.chosen) applyEffects(p.effects);
  return effects.chosen;
}

/** The person chose: on the page at once, then kept. */
export async function setEffects(e: Effects, shell: Shell | undefined) {
  applyEffects(e);
  if (shell) await shell.setPrefs({ effects: e }).catch(() => null);
}
