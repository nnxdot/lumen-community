// Side by Side's columns (SHELL-11, PANELS-50): each column is an App of its own on the window's one connection to the
// engine, showing one thread with everything a thread's screen has. The engine keeps one set of open threads for the
// connection, so a thread is closed there only once nothing in the window still shows it: neither the window's own App
// nor another column (`shown`). Toasts and failures go to the window's own App, which draws them.
import { FrameEngine, type EventListener, type StatusListener } from '../../engine/engine';
import type * as P from '../../protocol/types';
import { App } from '../../state/app.svelte';

const columns = new Set<App>();
let main: App | null = null;

/** Whether a thread is still shown in this window by an App other than `but`. */
function shown(id: string, but: App | null) {
  for (const a of [main, ...columns]) if (a && a !== but && a.detail?.id === id && !a.detail.closed) return true;
  return false;
}

/** The window's own App closes a thread on the engine only when no column shows it (installed once). */
function guardMain(app: App) {
  if (main === app) return;
  main = app;
  const e = app.engine as unknown as { threadClose: (p: P.Params<'thread.close'>) => Promise<void> };
  const close = e.threadClose.bind(app.engine);
  e.threadClose = (p) => (shown(p.id, app) ? Promise.resolve() : close(p));
}

/** A column's way to the window's engine: the same connection; its own close is a no-op. */
class Shared extends FrameEngine {
  owner: App | null = null;
  constructor(private inner: FrameEngine) {
    super();
  }
  protected async request<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>> {
    if (method === 'thread.close' && shown((params as { id: string }).id, this.owner)) return {} as P.Reply<M>;
    return this.inner.call(method, params);
  }
  listen(fn: EventListener) {
    return this.inner.listen(fn);
  }
  onStatus(fn: StatusListener) {
    return this.inner.onStatus(fn);
  }
  close() {}
}

/** A column's App, showing `id`. */
export function columnApp(window: App, id: string, layout: 'computer' | 'fold' = 'computer'): App {
  guardMain(window);
  const eng = new Shared(window.engine as unknown as FrameEngine);
  // `demo`: a column keeps no offline copy of its own; the window's App does that for every thread.
  const a = new App(eng, new URLSearchParams(typeof location === 'undefined' ? '' : location.search), { client: window.client, machineName: window.machineName, demo: true });
  eng.owner = a;
  a.setLayout(layout);
  a.sel = id;
  a.view = 'thread';
  a.say = (t, undo, note) => window.say(t, undo, note);
  a.warn = (t) => window.warn(t);
  a.fail = (e) => window.fail(e);
  // Round 13 (Sam's 11): a Fold's page has the thread's own More and the sheets its box raises; the window draws
  // sheets (and closes them by Back), so they are the window's, for this thread.
  if (layout === 'fold') {
    a.openSheet = (s) => {
      if (window.sel !== id) window.select(id, 'thread');
      window.openSheet(s);
    };
    a.closeSheet = () => window.closeSheet();
  }
  columns.add(a);
  void a.connect();
  return a;
}

export function endColumn(a: App) {
  const d = a.detail;
  columns.delete(a);
  if (d && !d.closed) {
    d.closed = true;
    if (d.opened) void a.engine.threadClose({ id: d.id }).catch(() => {});
  }
  a.dispose();
}
