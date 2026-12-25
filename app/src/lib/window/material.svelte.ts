// The window's material behind the thread list and the thread (round 12, lane mica; docs/UI-RULES.md rule 5's
// exception; docs/reports/R12-MICA.md). The shell draws it (src-tauri/src/material.rs: Mica on Windows 11, the
// sidebar's vibrancy on a Mac) and says when it is on; only then is `data-material="on"` on the root, and only then are
// the root's, the list's and the thread's grounds translucent (styles/material.css). Overlay text gets extra contrast over the window.
//
// Where the shell says nothing (a browser, a phone, the Fold, Linux, Windows 10, a window of its own) the attribute is
// never set and the switch in Settings is absent. static/accent.js puts the attribute on before the first paint from
// the last answer kept here, so a window with its material on does not first draw its list opaque.
import type { Shell } from '../shell/types';

const KEY = 'lumen.material';
const SCOPE = 'lumen.materialScope';

class MaterialState {
  sidebarOnly = $state(false);
  glass = $state(false);
  supportsGlass = $state(false);
  strength = $state(50);
  /** The shell can show it on this window: the switch shows. */
  can = $state(false);
  /** The person's switch (on unless turned off). */
  want = $state(true);
  /** On now: the window shows it and the page's grounds let it through. */
  on = $state(false);
}
export const material = new MaterialState();

/** A window of its own (`?window=…`) is never translucent. */
const ownWindow = () => typeof location !== 'undefined' && new URLSearchParams(location.search).has('window');

// The webview may report accessibility changes before the shell regains focus.
const opaqueQuery = '(prefers-reduced-transparency: reduce), (forced-colors: active), (prefers-contrast: more)';
let opaque: MediaQueryList | undefined;
let nativeOn = false;

function mark() {
  const on = material.can && material.want && nativeOn && !opaque?.matches && !ownWindow();
  material.on = on;
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  if (on) root.setAttribute('data-material', 'on');
  else root.removeAttribute('data-material');
  if (ownWindow()) return;
  try {
    if (on) localStorage.setItem(KEY, 'on');
    else localStorage.removeItem(KEY);
  } catch {
    /* storage refused: the next start draws the list opaque for a moment */
  }
}

// The native material covers the window. Its scope is a per-device UI preference.
export function setSidebarOnly(only: boolean, save = true) {
  material.sidebarOnly = only;
  document.documentElement.toggleAttribute('data-material-sidebar', only);
  if (save) try { localStorage.setItem(SCOPE, only ? 'sidebar' : 'app'); } catch { /* session only */ }
}

/** What the shell's settings say of it: `translucent` and `material` only where it can be. */
export function readMaterial(p: { translucent?: boolean; frosted?: boolean; material?: string } | null) {
  material.supportsGlass = typeof p?.frosted === 'boolean';
  material.glass = !!p?.frosted;
  if (typeof document !== 'undefined') {
    try { setSidebarOnly(localStorage.getItem(SCOPE) === 'sidebar', false); } catch { /* keep in memory */ }
    try { strength(Number(localStorage.getItem('lumen.materialStrength') ?? (material.supportsGlass ? 70 : 50)), false); }
    catch { strength(50, false); }
  }
  material.can = !!p && typeof p.translucent === 'boolean';
  material.want = p?.translucent !== false;
  nativeOn = p?.material === 'on';
  mark();
}

let offEvent: (() => void) | null = null;
/** At start, in the main window: asks the shell, then follows its word when the system's transparency or the window
 *  changes (an event; nothing runs at rest). Returns the way to stop. */
export async function materialFromShell(shell: Shell | undefined): Promise<() => void> {
  const p = shell ? await shell.prefs().catch(() => null) : null;
  offEvent?.();
  const media = typeof matchMedia === 'function' ? matchMedia(opaqueQuery) : undefined;
  opaque = media;
  readMaterial(p);
  const off = material.can ? shell?.onMaterial?.((on) => {
    nativeOn = on;
    mark();
  }) : undefined;
  if (material.can) media?.addEventListener?.('change', mark);
  const stop = () => {
    if (offEvent !== stop) return;
    media?.removeEventListener?.('change', mark);
    off?.();
    offEvent = null;
    opaque = undefined;
  };
  offEvent = stop;
  return stop;
}

/** The person turned the switch: the shell puts the material on or takes it away, and answers what the window does. */
export function strength(value: number, save = true) {
  material.strength = Number.isFinite(value) ? Math.max(0, Math.min(100, value)) : 50;
  const root = document.documentElement;
  root.style.setProperty('--material-strength', String(material.strength / 100));
  root.toggleAttribute('data-glass', material.glass);
  if (save) try { localStorage.setItem('lumen.materialStrength', String(material.strength)); } catch { /* session only */ }
}

export async function setTranslucent(on: boolean, shell: Shell | undefined, glass = material.glass) {
  const previous = material.want;
  material.want = on;
  if (!on) mark();
  const p = shell ? await shell.setPrefs({ translucent: on, frosted: glass }).catch(() => null) : null;
  if (material.want !== on) return;
  if (p) readMaterial(p);
  else {
    material.want = previous;
    mark();
  }
}
