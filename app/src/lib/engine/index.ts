// The one place that picks the engine.
// - Inside the Tauri app: the TauriEngine, which carries frames to lumen-engine through the shell. In a debug build
//   only, `?data=<set>` shows the MockEngine instead, loaded on demand.
// - In a browser: the MockEngine with `?data=` (the default), or the WsEngine with `?engine=ws&port=&token=`.
//   Both live in browser.ts, which the Tauri build swaps for browser-none.ts, so neither is in the app.
import type { Engine, EventListener, StatusListener } from './engine';
import { FrameEngine } from './engine';
import type * as P from '../protocol/types';
import type { MockEngine } from './mock/MockEngine';
import type { WsEngine } from './ws';
import type { DataName } from './mock/sets';
import { TauriEngine, inTauri } from './tauri';
import { pickBrowser } from './browser';
import { setLimitScale } from './limits';

export type { Engine } from './engine';

export interface Picked {
  engine: Engine;
  mock?: MockEngine;
  ws?: WsEngine;
  data?: DataName;
}

declare const __LUMEN_TAURI__: boolean;
declare const __LUMEN_DEBUG__: boolean;
const TAURI_BUILD = typeof __LUMEN_TAURI__ !== 'undefined' && __LUMEN_TAURI__;
const DEBUG = import.meta.env.DEV || (typeof __LUMEN_DEBUG__ !== 'undefined' && __LUMEN_DEBUG__);

export function pickEngine(search: URLSearchParams): Picked {
  // Round 16 (recover): the checks shorten every call's time limit (limits.ts); never in the app's own build.
  if (!TAURI_BUILD && search.get('callLimit')) setLimitScale(Number(search.get('callLimit')));
  if (TAURI_BUILD || inTauri()) {
    if (DEBUG && search.get('data')) return { engine: new Later(import('./mock/load').then((m) => m.mockFor(search))) };
    return { engine: new TauriEngine() };
  }
  // Round 9, lane cards: its data sets (?data=cards, cards-worst) come with the mock's own loader, not the first chunk.
  if (search.get('data')?.startsWith('cards')) return { engine: new Later(import('./mock/load').then((m) => m.mockFor(search))) };
  // Round 9, lane fix: a data set other than the demo comes with its own module, so the first script carries only the
  // demo's; the MockEngine (and `mock`, `data` on what is picked) arrive with it.
  // The WsEngine on a real lumen-engine (development and the end-to-end checks), loaded only then.
  if (search.get('engine') === 'ws' && !TAURI_BUILD) {
    const picked: Picked = {
      engine: new Later(
        import('./ws').then((m) => {
          const ws = new m.WsEngine(Number(search.get('port')), search.get('token') ?? '');
          picked.ws = ws;
          return ws as unknown as FrameEngine;
        }),
      ),
    };
    return picked;
  }
  const q = search.get('data');
  // Round 26, lane boat: ?boat=<scene> (mock/boat.ts) comes with the data sets' module too.
  if ((q && q !== 'demo') || search.has('models') || search.has('boat')) {
    const picked: Picked = {
      engine: new Later(
        import('./mock/sets').then((sets) => {
          const p = pickBrowser(search, sets);
          if (!p) throw new Error('no engine for a browser in this build');
          picked.mock = p.mock;
          picked.data = p.data;
          return p.engine as FrameEngine;
        }),
      ),
    };
    return picked;
  }
  const p = pickBrowser(search);
  if (!p) throw new Error('no engine for a browser in this build');
  return p;
}

/** An engine that arrives later (a module loaded on demand): calls and listeners wait for it. */
class Later extends FrameEngine {
  private events = new Set<EventListener>();
  private statuses = new Set<StatusListener>();
  constructor(private inner: Promise<FrameEngine>) {
    super();
    void inner.then((e) => {
      e.listen((f) => this.events.forEach((l) => l(f)));
      e.onStatus((s) => this.statuses.forEach((l) => l(s)));
    });
  }
  protected async request<M extends P.Method>(method: M, params: P.Params<M>): Promise<P.Reply<M>> {
    return (await this.inner).call(method, params);
  }
  listen(fn: EventListener) {
    this.events.add(fn);
    return () => void this.events.delete(fn);
  }
  onStatus(fn: StatusListener) {
    this.statuses.add(fn);
    return () => void this.statuses.delete(fn);
  }
  close() {
    void this.inner.then((e) => e.close());
  }
}
