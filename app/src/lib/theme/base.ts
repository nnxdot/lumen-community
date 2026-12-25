// Next's own theme as the base every theme's left-out tokens fall back to, and a token's colour read through it. Lane
// join (round 16): out of format.ts, so Settings → Appearance's themes (ThemesSection.svelte) load only these and not
// the whole theme checker, which comes with a save or an import (Settings' cap, pperf).
import lumen from './builtin/lumen.json';
import type { Theme } from '../protocol/types-themes';
import { normal } from './look';
import { colourRef, parseColour, type Rgba } from './colour';

/** Next's own file: the base every theme's left-out tokens fall back to. */
export const BASE = normal(lumen as unknown as Theme);

/** A mode's colour for a token as a theme gives it, over Next's, references followed (at most eight deep). */
export function effective(own: Record<string, string>, base: Record<string, string>, token: string): Rgba | null {
  let t = token;
  for (let i = 0; i < 8; i++) {
    const v = own[t] ?? base[t];
    if (v === undefined) return null;
    const r = colourRef(v);
    if (!r) return parseColour(v);
    t = r;
  }
  return null;
}

