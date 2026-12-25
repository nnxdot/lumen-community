// The window's own top on Windows and Linux (docs/reports/R3-TITLEBAR.md). There the window has no system title bar
// (`decorations: false` in tauri.windows.conf.json and tauri.linux.conf.json): the app's three 46 px bars are its top
// and the place to drag it, and the detail column's bar carries the window's keys. A Mac keeps its overlaid title bar
// with the traffic lights, a phone has no window, and a browser shows the keys only with ?os=windows&chrome=1 (or
// os=linux), for the checkers, where pressing them is only written down. The keys and what they call
// (window/WindowKeys.svelte, window/control.svelte.ts) load only where they show, so a Mac's first script carries none of it.
import { inTauri } from '../engine/in-tauri';
import { detectOs, iPadWebView, type Os } from '../platform';

const phone = () => typeof navigator !== 'undefined' && (/android|iphone|ipad/i.test(navigator.userAgent) || iPadWebView());

/** Round 11: whether this page is the desktop app (the Tauri shell on macOS, Windows or Linux), which is always a
 *  computer's layout, at any width. Known from the shell, not the width: inside Tauri and not a phone's or a tablet's
 *  web view (an iPad's says "Macintosh" and has a touch screen; a Mac has none). The shell's own `info()` answers later
 *  and is the last word (Host). In a browser, `?desktop=1` asks for it, for the checkers. */
export function desktopApp(search: URLSearchParams = new URLSearchParams(location.search)): boolean {
  if (search.get('desktop') === '1') return true;
  return inTauri() && !phone();
}

/** Whether this page draws the window's keys and leaves room for them. */
export function windowKeysShown(os: Os, search: URLSearchParams = new URLSearchParams(location.search)): boolean {
  if (os === 'mac' || phone()) return false;
  if (inTauri()) return true;
  return search.get('chrome') === '1' && (search.get('os') === 'windows' || search.get('os') === 'linux');
}

/** The bars' drag region (Tauri's `data-tauri-drag-region`). On Windows and Linux "deep": a press anywhere in the bar
 *  that is not on a control drags the window and a double-click maximizes it, the title's words included, as on a
 *  system title bar. Elsewhere bare, as before: only the bar's own empty space. */
export const dragRegion: '' | 'deep' =
  typeof location === 'undefined' || phone() || detectOs(new URLSearchParams(location.search)) === 'mac' ? '' : 'deep';
