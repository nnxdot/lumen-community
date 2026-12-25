// The engines a browser can have: the MockEngine (the checkers, the pictures, trying screens) and, for
// development and the end-to-end checks, the WsEngine on a real lumen-engine. The Tauri build replaces this file
// with browser-none.ts (vite.config.ts), so neither is in the app.
import { MockEngine, ROUND2 } from './mock/MockEngine';
import { demo } from './mock/demo';
import type { DataName } from './mock/sets';
type Sets = typeof import('./mock/sets');
import type { Picked } from './index';
import type { World } from './mock/world';
import { reached } from '../phone/route.svelte';
import { farOff } from './mock/far-off';

/** `sets`: the data sets other than the demo (the checkers' and the pictures' ?data=), loaded by index.ts only when
 *  one is asked for, so a page on the demo does not carry them (round 9, lane fix: the first script's cap). */
export function pickBrowser(search: URLSearchParams, sets?: Sets): Picked {
  const q = search.get('data') as DataName | null;
  const data: DataName = q && sets?.DATA_NAMES.includes(q) ? q : 'demo';
  // A phone's stand-in (?shell=client, the shell's browser stand-in): the local-only methods are refused, and with
  // &reach=0 the computer does not answer.
  const client = search.get('shell') === 'client';
  // ?features=none, or a comma list: the round-2 parts this engine says it has (all by default).
  const f = search.get('features');
  // r20-mentions: &mentions=typed adds the engine's typed mentions (models and projects named with "@").
  const typed = search.get('mentions') === 'typed' ? ['mentions-typed'] : [];
  // r24-tailscale: ?tailscale=<scene> adds the engine's Tailscale part and a set of three computers.
  const ts = search.get('tailscale');
  const tsf = ts ? ['tailscale', 'set'] : [];
  const features = f === null ? (typed.length || tsf.length ? [...ROUND2, ...typed, ...tsf] : undefined) : f === 'none' ? [...typed, ...tsf] : [...f.split(','), ...typed, ...tsf];
  const w = sets && data !== 'demo' ? sets.world(data) : demo(Date.now());
  // r12-settings: OpenCode with a full catalogue (?models=catalogue), with the data sets' module.
  if (sets && search.get('models') === 'catalogue') sets.catalogue(w);
  // Round 26, lane boat: ?boat=running|stopped|none|many|off|missing, the built-in add-on's scenes (mock/boat.ts).
  if (sets && search.get('boat')) sets.boatWorld(w, search.get('boat')!);
  const mock = new MockEngine(w, { still: search.has('still'), speed: Number(search.get('speed') ?? 1), client, unreachable: client && search.get('reach') === '0', ...(features ? { features } : {}), ...(search.get('account') === 'in' || search.get('account') === 'out' ? { account: search.get('account') as 'in' | 'out' } : {}), ...(search.get('guest') === '1' ? { guest: true } : {}) });
  // Round 28 (lane health, 120): ?far=off, an offline computer of the set refuses as the engine does (mock/far-off.ts).
  if (search.get('far') === 'off') farOff(mock);
  // ?held=set|key|certificate: the stand-in holds that file (PROTOCOL.md "A held engine"); ?route=…: which way a
  // phone's stand-in says it reached its computer (REMOTE.md), on the same network unless said.
  const held = search.get('held');
  if (held === 'set' || held === 'key' || held === 'certificate') mock.held = [{ part: held, file: { set: 'set.json', key: 'relay-key.der', certificate: 'remote-cert.der' }[held], why: 'this user may not read it' }];
  const route = search.get('route');
  if (client) reached.route = route === 'tailscale' || route === 'relay' ? route : 'network';
  // r24-tailscale (TAILSCALE.md): ?tailscale=on|off|stopped|exit|none|adapter|long: this computer's tailnet, a set of
  // three computers with their routes, `remote.tailscale` and `set.routes`. Loaded only when asked for.
  if (ts) void tailscaleStandIn(mock, w, ts);
  return { engine: mock, mock, data };
}

/** Puts the Tailscale part on the stand-in: its methods answered before the mock's own, the features said. */
async function tailscaleStandIn(mock: MockEngine, w: World, scene: string) {
  const m = await import('./mock/tailscale');
  if (!(m.SCENES as readonly string[]).includes(scene)) return;
  const now = Date.now();
  m.seed(w, scene as (typeof m.SCENES)[number], now);
  const book = {};
  const own = mock.call.bind(mock);
  const say = (e: string, d: unknown) => (mock as unknown as { emit(e: string, d: unknown): void }).emit(e, d);
  mock.call = ((method: string, p: Record<string, unknown>) => {
    try {
      const r = m.handle(w, book, method, p ?? {}, now, say);
      if (r !== null) return Promise.resolve(r);
    } catch (e) {
      return Promise.reject(e);
    }
    return own(method as never, p as never);
  }) as typeof mock.call;
  // What was asked before this part loaded is said again.
  say('remote', { remote: w.remote });
  say('set', { set: m.setState(w, book, now) });
}
