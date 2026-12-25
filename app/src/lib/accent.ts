// The person's accent colour (polish 12, noted by Sam on 2026-11-24): teal by default, blue, plum, orange or ink to
// choose. A preference of the device, not of the engine: kept by the app in the browser's storage (read before the
// first paint by static/accent.js) and, on a computer with a shell, in the shell's own settings too, which win when
// they differ. The colours themselves are in app.css (:root[data-accent]); nothing here knows a colour but the swatch.
import type { Shell } from './shell/types';

export const ACCENTS = ['teal', 'blue', 'plum', 'orange', 'ink'] as const;
export type Accent = (typeof ACCENTS)[number];
/** Each accent's own colour, for its swatch (the same values app.css gives --color-acc). */
export const ACCENT_COLOUR: Record<Accent, string> = { teal: '#0c6f61', blue: '#2459b8', plum: '#7a3e8e', orange: '#b8501f', ink: '#1d1d1c' };
const KEY = 'lumen.accent';

export const isAccent = (a: unknown): a is Accent => typeof a === 'string' && (ACCENTS as readonly string[]).includes(a);

/** The accent on the page now. */
export function accentNow(): Accent {
  const a = typeof document !== 'undefined' ? document.documentElement.getAttribute('data-accent') : null;
  return isAccent(a) ? a : 'teal';
}

/** Puts an accent on the page and keeps it in the browser's storage. */
export function applyAccent(a: Accent) {
  if (typeof document === 'undefined') return;
  if (a === 'teal') document.documentElement.removeAttribute('data-accent');
  else document.documentElement.setAttribute('data-accent', a);
  try {
    if (a === 'teal') localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, a);
  } catch {
    /* storage refused (a private window): the page still shows it */
  }
}

/** At start, on a computer: the shell's kept accent wins over the browser's copy. */
export async function accentFromShell(shell: Shell | undefined): Promise<Accent> {
  const p = shell ? await shell.prefs().catch(() => null) : null;
  if (p && isAccent(p.accent) && p.accent !== accentNow()) applyAccent(p.accent);
  return accentNow();
}

/** The person chose an accent: on the page at once, then kept. */
export async function setAccent(a: Accent, shell: Shell | undefined) {
  applyAccent(a);
  // Teal has no data-accent. Remember that an explicit choice still wins over an OTA default.
  if (typeof document !== 'undefined') {
    document.documentElement.setAttribute('data-accent-chosen','');
    try { localStorage.setItem('lumen.accentChosen', '1'); } catch { /* This session only. */ }
  }
  if (shell) await shell.setPrefs({ accent: a }).catch(() => null);
}
