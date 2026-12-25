// Round 23 (lane nightstart). Sam: "on mobile if the last synced custom lumen theme was dark, and you reopen the app, it
// shouldn't go to default white to flash bang me at 3am". The ground of the look last shown, in each mode, kept on the
// device: static/accent.js puts the one for the mode in force on the root before any stylesheet has loaded, and the
// shells paint their window with it before the page runs (Android's MainActivity from its own preferences, which the
// page fills through LumenAndroid.setGround; iPhone, iPad, Mac and Windows from the shell's settings, window.rs).
// The ground is the page's own: `--color-g`, which html and body draw (styles/inbox.css).
import type { Theme } from '../protocol/types-themes';
import { colourRef, parseColour } from './colour';
import lumen from './builtin/lumen.json';
import { themeNow } from '../theme';

export const GROUND_KEY = 'lumen.ground';

export interface Grounds {
  /** The theme the grounds are of. */
  id: string;
  /** `#rrggbb` in each mode, opaque. */
  light: string;
  dark: string;
}

/** Next's own grounds (builtin/lumen.json `g`): what a look that no longer exists, or none kept, falls back to. Never
 *  white in dark. static/accent.js holds the same two values (tests/nightstart.test.ts). */
export const NEXT_GROUNDS: Grounds = { id: 'lumen', light: lumen.modes.light.g, dark: lumen.modes.dark.g };

const hex = (n: number) => Math.round(Math.max(0, Math.min(255, n))).toString(16).padStart(2, '0');

/** A token's colour in one mode: the theme's value, else Next's; `var(--color-x)` followed (at most 8 steps). Null
 *  where it can't be read as a colour. */
function resolve(token: string, mine: Record<string, string>, next: Record<string, string>): [number, number, number, number] | null {
  let name = token;
  for (let i = 0; i < 8; i++) {
    const v = mine[name] ?? next[name];
    if (v === undefined) return null;
    const ref = colourRef(v);
    if (ref) {
      name = ref;
      continue;
    }
    return parseColour(v);
  }
  return null;
}

/** The ground of a theme in each mode, over Next's ground for that mode where the theme's is see-through (so a
 *  half-clear ground never reads as white), Next's ground where it can't be read. */
export function groundsOf(t: Theme, next: Theme): Grounds {
  const one = (m: 'light' | 'dark') => {
    const base = parseColour(NEXT_GROUNDS[m])!;
    const c = resolve('g', t.modes?.[m] ?? {}, next.modes?.[m] ?? {});
    if (!c) return NEXT_GROUNDS[m];
    const a = c[3];
    return `#${hex(c[0] * a + base[0] * (1 - a))}${hex(c[1] * a + base[1] * (1 - a))}${hex(c[2] * a + base[2] * (1 - a))}`;
  };
  return { id: t.id, light: one('light'), dark: one('dark') };
}

/** Whether a ground is dark (its relative luminance under 0.2): the bars' icons go light over it. */
export function isDarkGround(g: string): boolean {
  const c = parseColour(g);
  if (!c) return false;
  const f = (x: number) => ((x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]) < 0.2;
}

/** The grounds kept on this device, if any (checked: two `#rrggbb`). */
export function keptGrounds(): Grounds | null {
  try {
    const v = JSON.parse(localStorage.getItem(GROUND_KEY) || 'null') as Grounds | null;
    const ok = (s: unknown) => typeof s === 'string' && /^#[0-9a-f]{6}$/i.test(s);
    return v && typeof v.id === 'string' && ok(v.light) && ok(v.dark) ? v : null;
  } catch {
    return null;
  }
}

/** The ground for the mode in force: the kept one, else Next's. Never white in dark. */
export function groundFor(dark: boolean, kept: Grounds | null = keptGrounds()): string {
  return (kept ?? NEXT_GROUNDS)[dark ? 'dark' : 'light'];
}

interface Shells {
  LumenAndroid?: { setGround?(light: string, dark: string): void };
}
type GroundShell = { setPrefs(p: { ground?: { light: string; dark: string; theme?: string } }): Promise<unknown> } | undefined;

let shell: GroundShell;
/** The shell to tell (a computer's, an iPhone's): set once at start by Host.svelte. */
export function groundShell(s: GroundShell) {
  shell = s;
}

/** Keeps the grounds of the look now on the page, and tells the shells (only when they changed). */
export function keepGrounds(g: Grounds) {
  const before = keptGrounds();
  if (before && before.id === g.id && before.light === g.light && before.dark === g.dark) return;
  try {
    localStorage.setItem(GROUND_KEY, JSON.stringify(g));
  } catch {
    /* storage refused: the next start shows the mode's own ground */
  }
  try {
    (globalThis as unknown as Shells).LumenAndroid?.setGround?.(g.light, g.dark);
  } catch {
    /* an older Android shell: its window keeps the mode's own ground */
  }
  // The theme setting rides along for a phone's shell, which keeps none of its own (ground.rs).
  void shell?.setPrefs({ ground: { light: g.light, dark: g.dark, theme: themeNow() } }).catch(() => null);
}
