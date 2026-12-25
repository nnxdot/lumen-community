// Round 16, lane ghlinks: which paths a reply names are there, asked of the engine once a message (paths.check) and
// kept for the session, by thread; a path is drawn as a link only once it is known to be there. In the first script,
// small: the asking and what is known. Nothing here reads a disk: the engine does, once, for all of a message's paths.
import { SvelteMap } from 'svelte/reactivity';
import type { App } from '../../state/app.svelte';

export type PathFound = { path: string; kind: 'file' | 'folder' | 'program' | 'none'; rel?: string; text?: boolean };

const known = new SvelteMap<string, PathFound>();
const asking = new Set<string>();
const key = (tid: string, path: string) => `${tid}\u0000${path}`;
/** Paths asked at most at once: the engine's own most. */
const MOST = 64;

/** What is known of a path in a thread: undefined until the engine said. */
export const pathFound = (tid: string | undefined, path: string) => (tid ? known.get(key(tid, path)) : undefined);

/** Asks the engine, in one call, about the paths of one message not known yet. */
export function askPaths(app: App, tid: string, paths: string[]) {
  if (!app.has('reply-paths')) return;
  const todo = [...new Set(paths)].filter((p) => !known.has(key(tid, p)) && !asking.has(key(tid, p))).slice(0, MOST);
  if (!todo.length) return;
  for (const p of todo) asking.add(key(tid, p));
  void app.engine
    .call('paths.check', { threadId: tid, paths: todo })
    .then((r) => {
      for (const f of r.paths) known.set(key(tid, f.path), f);
    })
    .catch(() => {
      /* not known: drawn as words, asked again when the message is drawn again */
    })
    .finally(() => {
      for (const p of todo) asking.delete(key(tid, p));
    });
}

/** A path's own words, then whether it is on this device's own computer (the computer's own app, its own thread). */
export function pathHere(app: App, tid: string): boolean {
  const s = app.shells.get(tid);
  return app.layout === 'computer' && !app.client && (!s?.machineId || !!app.machine(s.machineId)?.self);
}
