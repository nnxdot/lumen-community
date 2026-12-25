// The person's theme (Settings → General → Appearance, POLISH.md "Settings as its own pop-up" and 26): Light, Dark,
// or Match the system. A preference of the device, like the accent: kept in the browser's storage (read before the
// first paint by static/accent.js), on a computer in the shell's own settings too (which win when they differ, and
// colour the window before the page runs), and on Android told to the activity for its bars. Nothing of it crosses
// the engine or the protocol: a phone paired with a computer chooses its own.
//
// Dark is on the root as data-theme="dark" (light has no attribute, as teal has none); the colours are in
// src/lib/styles/dark.css. Match the system follows prefers-color-scheme as it changes, with no reload.
import type { Shell } from './shell/types';
import { watchLook } from './look.svelte';
import { pressedAt, themeChange, themeSettled, watchPresses } from './theme-motion';

export const THEMES = ['light', 'dark', 'system'] as const;
export type Theme = (typeof THEMES)[number];
/** The themes that can be chosen: all three since the dark theme's pass (polish 26). */
export const THEMES_BUILT: readonly Theme[] = THEMES;
const KEY = 'lumen.theme';

export const isTheme = (t: unknown): t is Theme => typeof t === 'string' && (THEMES as readonly string[]).includes(t);

/** The theme kept on this device (Light when none is). */
export function themeNow(): Theme {
  try {
    const t = localStorage.getItem(KEY);
    return isTheme(t) ? t : 'light';
  } catch {
    return 'light';
  }
}

/** Android tells the page when the system's theme changes (MainActivity.onConfigurationChanged): the web view's own
 *  prefers-color-scheme does not follow a change made while the app is open. Unset elsewhere. */
let androidDark: boolean | null = null;
const query = () => (typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null);
/** Whether the system is dark now. */
export function systemDark(): boolean {
  return androidDark ?? !!query()?.matches;
}

/** Whether a theme draws dark now. */
export const darkFor = (t: Theme) => t === 'dark' || (t === 'system' && systemDark());

interface AndroidBridge {
  setTheme?(theme: string): void;
}
/** Puts a theme on the page (the attribute, at once), and on Android colours the status and navigation bars. */
export function applyTheme(t: Theme) {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  if (darkFor(t)) root.setAttribute('data-theme', 'dark');
  else root.removeAttribute('data-theme');
  try {
    (window as unknown as { LumenAndroid?: AndroidBridge }).LumenAndroid?.setTheme?.(t);
  } catch {
    /* an older Android shell: its bars stay as they were */
  }
}

let watching = false;
/** At start: the kept theme on the page (accent.js put it there already; this agrees with it), and Match the system
 *  followed from now on. A listener, nothing that runs at rest. */
export function startTheme() {
  applyTheme(themeNow());
  watchLook();
  // Round 23 (lane nightstart): accent.js's ground for the first frames comes off; the stylesheets draw it now.
  if (typeof document !== 'undefined') {
    document.documentElement.style.removeProperty('background-color');
    document.documentElement.style.removeProperty('color-scheme');
  }
  if (watching || typeof window === 'undefined') return;
  watching = true;
  watchPresses();
  query()?.addEventListener?.('change', () => {
    androidDark = null;
    followSystem();
  });
  (window as unknown as { __lumenSystemDark?: (d: boolean) => void }).__lumenSystemDark = (d: boolean) => {
    androidDark = d;
    followSystem();
  };
}

/** Round 27 (item 80): Match the system, as the system changes with no press: a plain fade. */
function followSystem() {
  if (themeNow() !== 'system' || typeof document === 'undefined') return;
  if (darkFor('system') === (document.documentElement.getAttribute('data-theme') === 'dark')) return applyTheme('system');
  void themeChange('fade', () => applyTheme('system'));
}

/** The person chose a theme: on the page at once, then kept. Answers what is kept now. */
export function setTheme(t: Theme): Theme {
  if (!THEMES_BUILT.includes(t)) return themeNow();
  try {
    if (t === 'light') localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, t);
  } catch {
    /* storage refused (a private window): the page still shows it */
  }
  applyTheme(t);
  return t;
}

/** The person chose (Appearance's Mode): on the page with motion, then kept; on a device with a shell kept there too, so
 *  the window opens in it before the page runs.
 *
 *  Round 27 (item 80, Sam: "swapping themes in Appearance does a weird flash"). The flash was this function's own
 *  doing. With the window's material on (a Mac's and Windows 11's default), the page's grounds are see-through, and
 *  round 17 took the material off (`data-material`) for the change so the light grounds were never drawn over the
 *  dark material: the whole page went opaque in the new mode at once, stayed so while the shell was asked (an IPC
 *  round trip and two frames), then went see-through again at once. Two jumps of every ground in about a tenth of a
 *  second, on top of each key's own colour transition running on its own time. Now: the new mode comes in by the
 *  ripple over the page as it was (still over the old material, so nothing is tinted); only once it covers the window
 *  is the shell told (the material changes under the opaque page, unseen), and the see-through grounds come back in a
 *  fade, not a jump. */
type ModeRequest = { t: Theme; shell: Shell | undefined; from?: { x: number; y: number } | null };
let revealTimer: ReturnType<typeof setTimeout> | undefined;
let pendingMode: ModeRequest | undefined;
let modeTask: Promise<Theme> | undefined;

// View Transition callbacks may still run after skipTransition(). Only one change
// may own the native backdrop at a time. Coalesce rapid presses to the last one.
export function chooseTheme(t: Theme, shell: Shell | undefined, from?: ModeRequest['from']): Promise<Theme> {
  pendingMode = { t, shell, from: from ?? pressedAt(800) };
  return modeTask ??= applyModes();
}

async function applyModes(): Promise<Theme> {
  let kept = themeNow();
  try {
    while (pendingMode) {
      const request = pendingMode;
      pendingMode = undefined;
      kept = await changeMode(request);
      await themeSettled();
    }
    return kept;
  } finally {
    modeTask = undefined;
  }
}

async function changeMode({ t, shell, from }: ModeRequest): Promise<Theme> {
  if (!THEMES_BUILT.includes(t)) return themeNow();
  const root = typeof document === 'undefined' ? null : document.documentElement;
  const swaps = !!root && darkFor(t) !== (root.getAttribute('data-theme') === 'dark');
  const held = swaps && !!shell && root!.getAttribute('data-material') === 'on';
  let kept: Theme = t;
  if (swaps) {
    await themeChange('ripple', () => {
      if (held) root!.removeAttribute('data-material');
      kept = setTheme(t);
    }, { from: from ?? pressedAt(800) });
    // The ripple plays over the material as it was; the shell hears of the new mode once it has covered the window.
    if (held) await themeSettled();
  } else kept = setTheme(t);
  const p = shell ? await shell.setPrefs({ theme: kept }).catch(() => null) : null;
  if (held) {
    await new Promise<void>((r) => requestAnimationFrame(() => requestAnimationFrame(() => r())));
    // Back as the shell now says (it may have taken the material away meanwhile).
    let still = true;
    try {
      still = localStorage.getItem('lumen.material') === 'on';
    } catch {
      /* storage refused: as the shell said */
    }
    if (p?.material !== 'off' && still && root!.getAttribute('data-material') !== 'on') {
      // Reveal the new backdrop through the surfaces themselves. A second
      // full-window snapshot here can flash on a transparent WebView.
      root!.setAttribute('data-material-return', '');
      root!.setAttribute('data-material', 'on');
      clearTimeout(revealTimer);
      revealTimer = setTimeout(() => root!.removeAttribute('data-material-return'), 260);
    }
  }
  return kept;
}

/** At start, on a computer: the shell's kept theme wins over the browser's copy. */
export async function themeFromShell(shell: Shell | undefined): Promise<Theme> {
  startTheme();
  const p = shell ? await shell.prefs().catch(() => null) : null;
  if (p && isTheme(p.theme) && p.theme !== themeNow()) setTheme(p.theme);
  return themeNow();
}
