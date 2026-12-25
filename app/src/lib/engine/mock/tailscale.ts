// r24-tailscale (Next/docs/TAILSCALE.md): the stand-in's Tailscale, for the pictures and the tests. With
// `?tailscale=<scene>` the mock says this computer's tailnet (`RemoteState.tailscale`), has a set of three computers
// whose routes can be moved, added and removed (`set.routes`), and takes `remote.tailscale`. Made-up names only.
import type * as P from '../../protocol/types';
import type { World } from './world';
import { kindOf, readRoute } from '../../devices/routes';
import { EngineError } from '../../protocol/types';

export const SCENES = ['on', 'off', 'stopped', 'exit', 'none', 'adapter', 'long'] as const;
export type Scene = (typeof SCENES)[number];

const MAGIC = 'mac-mini.tail1234.ts.net';
const LONG = 'sams-very-long-named-mac-mini-in-the-studio.tail9a8b7c6d5e.ts.net';

/** This computer's tailnet in a scene, and the relay's stage and hint where the scene has one. */
export function seed(w: World, scene: Scene, now: number): void {
  const r = w.remote;
  const name = scene === 'long' ? LONG : MAGIC;
  const on = (extra: Partial<P.TailnetState> = {}): P.TailnetState => ({ on: true, use: true, name, addresses: ['100.101.7.9', 'fd7a:115c:a1e0::6c01:709'], how: 'app', at: now, ...extra });
  delete r.tailscale;
  delete r.relayStage;
  delete r.reachHint;
  if (scene === 'on' || scene === 'long') r.tailscale = on();
  if (scene === 'off') r.tailscale = on({ use: false });
  if (scene === 'stopped') r.tailscale = { on: false, use: true, name, addresses: [], how: 'app', at: now };
  if (scene === 'adapter') r.tailscale = { on: true, use: true, addresses: ['100.101.7.9'], how: 'adapter', at: now };
  if (scene === 'exit') {
    r.tailscale = on({ exitNode: { name: 'amsterdam-box', online: true } });
    r.lumenRelay = { on: true, ready: 'yes', address: 'relay.example' };
    r.relay = { address: 'relay.example', hostId: 'abcdefghijklmnopqrstuvwxyz234567', reach: 'waiting', problem: 'unreachable', retryAt: now + 20_000, lumen: true };
    r.relayStage = 'connect';
    r.reachHint = { kind: 'exit-node', name: 'amsterdam-box' };
  }
  r.addresses = ['192.168.1.20:47611', ...(r.tailscale?.on && r.tailscale.use ? ['100.101.7.9:47611', `${name}:47611`] : []), 'mac-mini.local:47611'];
}

type Book = Record<string, { added: string[]; order: string[]; how?: P.RouteOrder }>;

/** What each other computer says of itself. */
const LEARNED: Record<string, string[]> = {
  'm-buildbox': ['10.0.4.12:47611', '100.77.3.4:47611', 'build-box.tail1234.ts.net:47611'],
  'm-workpc': ['192.168.1.31:47611', '100.88.1.2:47611', 'workpc.tail1234.ts.net:47611', 'workpc.local:47611'],
};

function routesOf(id: string, book: Book): P.PeerRoute[] {
  const b = book[id] ?? { added: [], order: [] };
  const learned = LEARNED[id] ?? [];
  const added = (a: string) => b.added.includes(a);
  const rank = (k: P.RouteKind) => ({ network: 0, tailscale: 1, added: 2, relay: 3 })[k];
  const out: P.PeerRoute[] = [];
  const has = (a: string) => out.some((r) => r.address === a);
  const row = (a: string): P.PeerRoute => (added(a) ? { address: a, kind: 'added', added: true } : { address: a, kind: kindOf(a) });
  for (const a of b.order) if ((learned.includes(a) || added(a)) && !has(a)) out.push(row(a));
  for (const a of [...learned, ...b.added]) {
    if (has(a)) continue;
    const r = row(a);
    const at = out.map((x) => rank(x.kind) <= rank(r.kind)).lastIndexOf(true) + 1;
    out.splice(at, 0, r);
  }
  return out;
}

/** The set as the stand-in has it. */
export function setState(w: World, book: Book, now: number): P.SetState {
  const self = w.machines.find((m) => m.self)!;
  const members: P.SetMember[] = [
    { id: 'c-self', kind: 'computer', name: self.name, os: 'mac', addedAt: now - 9 * 86_400_000, addedBy: 'c-self', machine: self.id, online: true, link: 'this', self: true, pq: undefined },
    {
      id: 'c-buildbox', kind: 'computer', name: 'build-box', os: 'linux', addedAt: now - 6 * 86_400_000, addedBy: 'c-self', machine: 'm-buildbox', online: true, link: 'direct', pq: true,
      route: { address: '100.77.3.4:47611', kind: 'tailscale' }, routes: routesOf('m-buildbox', book), ...(book['m-buildbox']?.how ? { routeOrder: book['m-buildbox'].how } : {}),
    },
    {
      id: 'c-workpc', kind: 'computer', name: 'workpc', os: 'windows', addedAt: now - 3 * 86_400_000, addedBy: 'c-self', machine: 'm-workpc', online: false, link: 'unreachable', since: now - 40 * 60_000, why: 'nothing answers at 192.168.1.31:47611; the relay says it is not connected (asleep, off, or Lumen Next is closed)',
      routes: routesOf('m-workpc', book), ...(book['m-workpc']?.how ? { routeOrder: book['m-workpc'].how } : {}),
    },
  ];
  for (const d of w.remote.devices) members.push({ id: d.id, kind: 'device', name: d.name, os: d.os, addedAt: d.pairedAt, addedBy: 'c-self', online: d.online, ...(d.lastSeenAt ? { lastSeenAt: d.lastSeenAt } : {}), ...(d.pq !== undefined ? { pq: d.pq } : {}) });
  return { setId: 'set-demo', me: 'c-self', members, guests: [] };
}

/** The stand-in's methods for this part: `remote.tailscale`, `set.get` and `set.routes`. `null`: not this part's. */
export function handle(w: World, book: Book, method: string, p: Record<string, unknown>, now: number, emit: (e: string, d: unknown) => void): unknown {
  if (method === 'remote.tailscale') {
    const t = w.remote.tailscale;
    if (t) {
      t.use = p.on === true;
      w.remote.addresses = ['192.168.1.20:47611', ...(t.on && t.use ? ['100.101.7.9:47611', ...(t.name ? [`${t.name}:47611`] : [])] : []), 'mac-mini.local:47611'];
    }
    emit('remote', { remote: w.remote });
    return w.remote;
  }
  if (method === 'set.get') return setState(w, book, now);
  if (method === 'set.routes') {
    const id = String(p.machineId);
    if (!LEARNED[id]) throw new EngineError('not-found', 'no such computer in the set');
    const order: string[] = [];
    for (const g of (p.routes as string[]) ?? []) {
      const r = readRoute(g);
      if (!r) throw new EngineError('bad-request', `not an address: ${g}`);
      if (!order.includes(r)) order.push(r);
    }
    book[id] = { added: order.filter((a) => !LEARNED[id].includes(a)), order, how: (p.order as P.RouteOrder | undefined) ?? book[id]?.how };
    const s = setState(w, book, now);
    emit('set', { set: s });
    return s;
  }
  return null;
}
