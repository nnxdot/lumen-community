// The one place that picks the shell: the Tauri shell inside the app (./tauri, the Tauri lane's), and the browser
// stand-in (./browser) everywhere else. A plain browser page that asks for nothing in the query is a computer: it
// gets a host at once, so its first paint waits for no file; the stand-in loads only for ?shell= and the like.
import type { Shell } from './types';

export type { Shell, ShellError, ShellPrefs } from './types';

const inTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

/** The Tauri module's shell, whatever name it exports it under: an object with info(), or a function making one. */
function found(m: Record<string, unknown>): Shell | null {
  const isShell = (v: unknown): v is Shell => !!v && typeof v === 'object' && typeof (v as Shell).info === 'function';
  for (const k of ['shell', 'tauriShell', 'default', 'TauriShell', 'makeShell', 'createShell']) {
    const v = m[k];
    if (isShell(v)) return v;
    if (typeof v === 'function') {
      try {
        const made = /^[A-Z]/.test(k) ? new (v as new () => unknown)() : (v as () => unknown)();
        if (isShell(made)) return made;
      } catch {
        /* not a maker */
      }
    }
  }
  for (const v of Object.values(m)) if (isShell(v)) return v;
  return null;
}

/** A computer in a browser: its own engine, no pairing, no camera; folders are typed, not picked; a file is saved
 *  as a download and a link opens in a new tab; files are attached through the page's own input and drop. */
const host: Shell = {
  info: async () => ({ kind: 'host', os: 'mac', deviceName: '' }),
  pair: () => Promise.reject('unreachable'),
  forget: async () => {},
  scan: async () => null,
  pickFolder: async () => null,
  // Loaded when first used (the first script carries none of it).
  saveFile: async (name, text, mime) => (await import('./browser')).download(name, text, mime),
  // At once, in the click's own turn: a browser may refuse a tab opened later.
  async openLink(url) {
    if (/^https?:\/\//i.test(url)) window.open(url, '_blank', 'noopener');
  },
  byPath: false,
  pickFiles: async () => [],
  onFileDrop: () => () => {},
  // A browser shows no notices and has no tray.
  viewing: () => {},
  onOpen: () => () => {},
  prefs: async () => null,
  setPrefs: async () => null,
  notifyState: async () => 'unknown',
};

/** The shell once it is known (after the page's first await of getShell), for code that must not wait: a file
 *  input may only be opened in the same turn as the click that asked for it. */
export let knownShell: Shell | null = null;

let picked: Promise<Shell> | null = null;
export function getShell(search: URLSearchParams = new URLSearchParams(location.search)): Promise<Shell> {
  picked ??= (async () => {
    if (inTauri()) {
      // A Vite glob, so a checkout without the Tauri lane's file still builds.
      const mods = import.meta.glob<Record<string, unknown>>('./tauri.ts');
      const load = mods['./tauri.ts'];
      if (load) {
        const s = found(await load());
        if (s) return s;
      }
    }
    if (!['shell', 'paired', 'reach', 'scan'].some((k) => search.has(k))) return host;
    const { BrowserShell } = await import('./browser');
    return new BrowserShell(search);
  })().then((s) => (knownShell = s));
  return picked;
}
