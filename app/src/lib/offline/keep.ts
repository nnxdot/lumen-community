// Where the offline copy and the outbox are kept (REMOTE.md, round 9): the app's own folder through the shell (the
// Tauri app, src-tauri/src/keep.rs). In a browser (development and the checkers) the page's own storage with ?keep=1,
// else this page's memory only, so a checker's page never finds what another page left.
import type { Shell } from '../shell/types';

export type KeepName = 'copy' | 'outbox';
export interface Keep {
  read(name: KeepName): Promise<string | null>;
  write(name: KeepName, text: string): Promise<boolean>;
  clear(): Promise<void>;
}
const PREFIX = 'lumen-next-keep:';
/** Kept in memory for this page: a restarted App (the checkers' __lumenRestart) finds it. */
const memory = new Map<string, string>();

function store(): Storage | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage;
  } catch {
    return null;
  }
}

/** A browser's keep: the page's storage when asked for, else memory. */
export function browserKeep(kind: 'client' | 'host', persist: boolean): Keep {
  const key = (n: KeepName) => `${PREFIX}${kind}:${n}`;
  return {
    async read(n) {
      const s = persist ? store() : null;
      try {
        return s ? s.getItem(key(n)) : (memory.get(key(n)) ?? null);
      } catch {
        return null;
      }
    },
    async write(n, t) {
      const s = persist ? store() : null;
      try {
        if (s) s.setItem(key(n), t);
        else memory.set(key(n), t);
        return true;
      } catch {
        return false;
      }
    },
    async clear() {
      clearBrowserKeep(kind);
    },
  };
}

/** Everything a browser kept for this kind of app (Forget this computer, in the stand-in shell). */
export function clearBrowserKeep(kind: 'client' | 'host') {
  for (const k of [...memory.keys()]) if (k.startsWith(`${PREFIX}${kind}:`)) memory.delete(k);
  const s = store();
  if (!s) return;
  try {
    for (const k of Object.keys(s)) if (k.startsWith(`${PREFIX}${kind}:`)) s.removeItem(k);
  } catch {
    /* storage refused */
  }
}

export function keepFor(shell: Shell | null, kind: 'client' | 'host', search: URLSearchParams): Keep {
  if (shell?.keepRead && shell.keepWrite) {
    const sh = shell;
    return {
      read: (n) => sh.keepRead!(n),
      write: (n, t) => sh.keepWrite!(n, t),
      clear: () => (sh.keepClear ? sh.keepClear() : Promise.resolve()),
    };
  }
  return browserKeep(kind, search.get('keep') === '1');
}
