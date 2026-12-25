// Updates (docs/UPDATES.md): what the screens know of this computer's updates, kept as its `update` events say.
// A computer's app also asks its shell whether it can install (it may be a copy that cannot update itself) and has
// it download and restart; a paired phone asks that computer to do the work.
import { invoke } from '../shell/invoke';
import type { App } from './app.svelte';
import type * as P from '../protocol/types';
import { inTauri } from '../engine/in-tauri';

/** What the shell says of this copy (`shell_update_info`). */
export interface ShellUpdates {
  canUpdate: boolean;
  kind: string | null;
  setUp: boolean;
  downloading: number | null;
  waiting: boolean;
}

class Store {
  s = $state.raw<P.UpdateState | null>(null);
  shell = $state.raw<ShellUpdates | null>(null);
  /** Restart once every turn has ended (asked for, not yet done). */
  waiting = $state(false);
  /** The question before a restart with turns working. */
  asking = $state(false);
  read = false;
  generation = 0;
}

/** Settings' Updates: read now, not when the page is idle. */
export function readNow(app: App) {
  const s = ups(app);
  void load(app, s, app.client);
}

export function updateError(e: unknown): string {
  const code = (e as { code?: string } | null)?.code;
  if (code === 'unauthorized') return 'This device needs member access to request updates.';
  if (e instanceof Error && code && code !== 'internal' && e.message) return e.message;
  return 'Could not reach the updater. Check the connection and try again.';
}

export function lostReply(e: unknown) {
  return e instanceof Error && /disconnected|not connected|connection (lost|closed)|link .*dropped|stopped answering|did not answer/i.test(e.message);
}
const stores = new WeakMap<App, Store>();

export function ups(app: App): Store {
  let st = stores.get(app);
  if (!st) {
    const s = (st = new Store());
    stores.set(app, s);
    app.engine.listen((f) => {
      if (f.event !== 'update') return;
      // Native desktop handling keeps working with no visible webview.
      const u = f.data.update;
      if (local(app) && inTauri() && (u.restartAsked || s.s?.restartAsked)) {
        s.waiting = !!u.restartAsked && u.phase === 'ready';
      }
      s.s = u;
    });
    // Nothing about an update is urgent at start: the first read waits until the page is idle (at most 2 s), so the
    // first paint carries none of it. Settings reads at once (`now`).
    const later = (globalThis as { requestIdleCallback?: (f: () => void, o: { timeout: number }) => void }).requestIdleCallback;
    if (later) later(() => void load(app, s), { timeout: 2000 });
    else setTimeout(() => void load(app, s), 0);
  }
  return st;
}

async function load(app: App, s: Store, refresh = false) {
  if (app.guest || !app.has('updates') || (s.read && !refresh)) return;
  const generation = ++s.generation;
  const before = s.s;
  s.read = true;
  try {
    const current = await app.engine.call('update.get', {});
    // A restart may have been requested before the listener attached. A newer event wins.
    if (generation === s.generation && s.s === before) s.s = current;
  } catch {
    if (generation === s.generation) s.read = false;
  }
  if (inTauri() && !app.client) {
    try {
      s.shell = await invoke<ShellUpdates | null>('shell_update_info');
      s.waiting = !!s.shell?.waiting;
    } catch {
      s.shell = null;
    }
  }
}

/** The page is in the app on the computer itself, which can install. */
export function local(app: App) {
  return !app.client;
}

export async function setUpdates(app: App, p: P.Params<'update.set'>) {
  try {
    ups(app).s = await app.engine.call('update.set', p);
  } catch (e) {
    app.fail(e);
  }
}

export async function checkNow(app: App) {
  try {
    const store = ups(app);
    const before = store.s;
    const reply = await app.engine.call('update.check', {});
    if (store.s === before) store.s = reply;
  } catch (e) {
    app.warn(updateError(e));
  }
}

export async function seen(app: App) {
  try {
    ups(app).s = await app.engine.call('update.seen', {});
  } catch (e) {
    app.fail(e);
  }
}

/** Download what the engine chose: the app's shell, or a lone engine itself. */
export async function download(app: App) {
  const st = ups(app);
  const s = st.s;
  if (!s?.offer) return;
  try {
    if (s.carrier === 'app' && inTauri()) await invoke('shell_update_download', { build: s.offer.build });
    else st.s = await app.engine.call('update.apply', {});
  } catch (e) {
    app.fail(e);
  }
}

/** Restart to update. With turns working it asks first (`asking`); `now` or `whenDone` answers it. */
export async function restart(app: App, how: 'ask' | 'now' | 'whenDone' = 'ask') {
  const st = ups(app);
  if (how === 'ask' && app.working > 0) {
    st.asking = true;
    return;
  }
  st.asking = false;
  if (!inTauri() && how === 'whenDone') {
    // In a browser the page waits (UpdateLine.svelte restarts once nothing works).
    st.waiting = true;
    return;
  }
  try {
    if (inTauri()) {
      const r = await invoke<string>('shell_update_restart', { now: how !== 'whenDone' });
      st.waiting = r === 'waiting';
    } else {
      // Consume the queued restart before applying it. The browser stays
      // open after the mock engine updates and must announce the new build.
      st.waiting = false;
      st.s = await app.engine.call('update.apply', {});
    }
  } catch (e) {
    // A shell that can't restart must tell the requester, which otherwise waits indefinitely.
    const build = st.s?.offer?.build;
    if (build && st.s?.restartAsked && local(app) && inTauri()) {
      await app.engine.call('update.report', { build, phase: 'failed', error: e instanceof Error ? e.message : String(e) }).catch(() => {});
    }
    app.fail(e);
  }
}

export async function dontWait(app: App) {
  const st = ups(app);
  st.waiting = false;
  if (inTauri()) await invoke('shell_update_cancel').catch(() => {});
  if (st.s?.restartAsked) await setUpdates(app, { restart: false });
}
