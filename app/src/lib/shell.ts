// What the Tauri shell adds to the page, and nothing outside it: the system's folder picker for Add a project,
// links in a reply opened in the browser (never in the app's own window), room for a Mac's traffic lights, and a
// note to the shell's log when the engine's content is first drawn. In a browser every part is off.
import { invoke } from './shell/invoke';
import { inTauri } from './engine/in-tauri';
import type { Os } from './platform';

/** Errors on the page go to the shell's log: an app's web view has no console to read. Set up when this module
 *  loads, so an error while the page starts is caught too. */
if (inTauri()) {
  const say = (line: string) => void invoke('ui_log', { line: line.slice(0, 2000) }).catch(() => {});
  window.addEventListener('error', (e) => say(`error: ${e.message} at ${e.filename}:${e.lineno}`));
  window.addEventListener('unhandledrejection', (e) => say(`unhandled: ${String((e.reason as Error)?.stack ?? e.reason)}`));
}

/** The window's traffic lights on a Mac with the overlaid title bar: the space the three bars leave for them. */
const MAC_INSET = '78px';

export const shell = {
  get on() {
    return inTauri();
  },
  /** The system's folder picker; the chosen folder's absolute path, or null when it was closed. */
  async pickFolder(title: string): Promise<string | null> {
    const r = await invoke<string | string[] | null>('plugin:dialog|open', { options: { directory: true, multiple: false, title } });
    return Array.isArray(r) ? (r[0] ?? null) : r;
  },
  async openUrl(url: string) {
    await invoke('plugin:opener|open_url', { url });
  },
  /** Opens the folder that holds the engine's and the app's logs in the system's file manager (SETTINGS.md). The
   *  shell knows the folder; the page never names it. False where there is none (a phone, a browser). */
  async openLogs(): Promise<boolean> {
    if (!inTauri()) return false;
    return invoke<boolean>('shell_open_logs');
  },
};

/** Sets the page up for the shell. Returns a function that undoes it. */
export function installShell(os: Os): () => void {
  if (!inTauri()) return () => {};
  if (os === 'mac') document.documentElement.style.setProperty('--inset-left', MAC_INSET);
  const click = (e: MouseEvent) => {
    const a = (e.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
    if (!a || !/^https?:\/\//i.test(a.href)) return;
    e.preventDefault();
    void shell.openUrl(a.href).catch(() => {});
  };
  document.addEventListener('click', click, true);
  return () => document.removeEventListener('click', click, true);
}

/** Tells the shell's log when the page has the engine's content (hello and sync done, the first thread opened),
 *  and, separately, when it first draws a frame: a web view draws nothing while the screen is locked or asleep. */
export function reportReady() {
  if (!inTauri()) return;
  const fp = performance.getEntriesByName('first-contentful-paint')[0]?.startTime ?? -1;
  void invoke('ui_ready', { firstPaintMs: fp, contentMs: performance.now() }).catch(() => {});
  requestAnimationFrame(() => {
    const paint = performance.getEntriesByName('first-contentful-paint')[0]?.startTime;
    void invoke('ui_log', { line: `first frame drawn ${Math.round(performance.now())} ms after the page started${paint !== undefined ? `; first contentful paint at ${Math.round(paint)} ms` : ''}` }).catch(() => {});
  });
}

/** The first event of each kind the page receives, for the shell's log: once per kind, so it costs nothing after. */
const seenKinds = new Set<string>();
export function noteEvent(kind: string) {
  if (seenKinds.has(kind) || !inTauri()) return;
  seenKinds.add(kind);
  void invoke('ui_log', { line: `the page received its first ${kind} event` }).catch(() => {});
}
