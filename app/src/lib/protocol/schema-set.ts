// The set (docs/SET.md): the runtime checks of its methods, its event and its objects. Not in the first script: the
// MockEngine does not check these methods' params, and the engine does; they load with the tests that merge them over
// schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { Agent, Device, RemoteState, arr, bool, id, lit, num, obj, opt, str, type Check } from './schema';

const isTrue: Check<true> = (v, p, c) => {
  if (v !== true) c.errors.push(`${p}: expected true, got ${JSON.stringify(v)}`);
};

const os = lit('android', 'ios', 'mac', 'windows', 'linux');
const kind = lit('device', 'computer');
const routeKind = lit('network', 'tailscale', 'added', 'relay');
export const Reach = obj({
  addresses: arr(str),
  relay: opt(obj({ address: str, hostId: str })),
  fingerprint: opt(str),
  at: num,
});
export const SetMember = obj({
  id,
  kind,
  name: str,
  os: opt(os),
  addedAt: num,
  addedBy: id,
  machine: opt(id),
  online: bool,
  link: opt(lit('this', 'direct', 'relay', 'connecting', 'unreachable')),
  since: opt(num),
  why: opt(str),
  lastSeenAt: opt(num),
  reach: opt(Reach),
  self: opt(isTrue),
  pq: opt(bool),
  pqSeen: opt(bool),
  pqRefusedAt: opt(num),
  // r24-tailscale (TAILSCALE.md)
  route: opt(obj({ address: str, kind: routeKind })),
  routes: opt(arr(obj({ address: str, kind: routeKind, added: opt(bool) }))),
  routeOrder: opt(lit('fastest', 'saved')),
});
export const JoinAsk = obj({ id, kind, name: str, os: opt(os), words: str, at: num });
export const SetState = obj({
  setId: id,
  me: id,
  members: arr(SetMember),
  guests: arr(Device),
  asks: opt(arr(JoinAsk)),
  guestCode: opt(isTrue),
  guestThreadId: opt(id),
  joining: opt(obj({ state: lit('trying', 'joined', 'failed'), message: opt(str), at: num })),
});
// R20-PQ-IDS: `set.pqkey`'s statement (a member's post-quantum key, signed by it with both keys; CRYPTO.md).
const PqKeyStatement = obj({
  v: num,
  set: str,
  kind: lit('pqkey'),
  member: obj({ id, kind, name: opt(str), os: opt(os), key: opt(str), tokenHash: opt(str), machine: opt(id), pq: opt(str) }),
  by: id,
  at: num,
  keep: opt(arr(str)),
  sig: opt(str),
  pqsig: opt(str),
});
export const SetFolders = obj({
  path: str,
  parent: opt(str),
  folders: arr(obj({ name: str, path: str, git: opt(isTrue) })),
  more: opt(isTrue),
});
const who = obj({ id, name: str, kind });
export const HistoryEntry = obj({
  id: str,
  at: num,
  kind: lit('add', 'remove', 'name', 'key'),
  member: who,
  by: who,
  heard: opt(obj({ yes: arr(id), notYet: arr(id) })),
});
export const SetHistoryReply = obj({ entries: arr(HistoryEntry) });
const empty = obj({});

export const SET_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'set.get': { params: empty, reply: SetState },
  'set.key': { params: obj({ key: str }), reply: empty },
  'set.pqkey': { params: obj({ key: str, statement: opt(PqKeyStatement) }), reply: obj({ statement: opt(PqKeyStatement) }) },
  'set.join': { params: obj({ link: str }), reply: SetState },
  'set.routes': { params: obj({ machineId: id, routes: arr(str), order: opt(lit('fastest', 'saved')) }), reply: SetState },
  'set.answer': { params: obj({ id, allow: bool }), reply: empty },
  'set.folders': { params: obj({ machineId: opt(id), path: opt(str) }), reply: SetFolders },
  'set.machine': { params: obj({ machineId: id, refreshAgent: opt(str) }), reply: obj({ agents: arr(Agent), defaultAgent: opt(str), cached: opt(bool), seenAt: opt(num) }) },
  'remote.pair.guest': { params: obj({ threadId: opt(id) }), reply: RemoteState },
  'set.ask': { params: obj({ addresses: arr(str), fingerprint: str, relay: opt(obj({ address: str, hostId: str })) }), reply: SetState },
  'set.history': { params: empty, reply: SetHistoryReply },
};
export const SET_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { set: obj({ set: SetState }) };
export const SET_OBJECTS = { SetState, SetMember, Reach, JoinAsk, SetFolders } as const;

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { set: Same<Of<typeof SetState>, P.SetState>; member: Same<Of<typeof SetMember>, P.SetMember>; folders: Same<Of<typeof SetFolders>, P.SetFolders> } = {
  set: true,
  member: true,
  folders: true,
};
void sameShapes;
