// Push (docs/PUSH.md): the runtime checks of its methods, its event and its objects. Not in the first script (the
// MockEngine does not check these methods' params, and the engine does); the tests merge them over schema.ts's.
import type * as P from './types';
import { Alert, arr, bool, id, int, lit, num, obj, opt, str, tagged, type Check } from './schema';

const service = lit('fcm', 'apns');
const problem = lit('no-relay', 'relay-has-no-push', 'unreachable', 'limited', 'refused');
export const PushMine = obj({ registered: bool, relay: bool, problem: opt(problem) });
export const PushDevice = obj({ deviceId: id, service, since: num, lastAt: opt(num) });
export const PushState = obj({ relay: bool, devices: arr(PushDevice), problem: opt(problem), problemAt: opt(num) });
// LIVE.md (round 23): a computer's live threads, by event, by `live.get` and by push.
const stepKind = lit('read', 'edit', 'write', 'run', 'search', 'fetch', 'think', 'tool', 'agent');
export const LiveThread = obj({
  threadId: id,
  title: str,
  agentId: str,
  agent: str,
  projectId: opt(id),
  project: opt(str),
  color: opt(str),
  iconV: opt(str),
  state: lit('working', 'asks', 'done'),
  startedAt: num,
  step: opt(obj({ kind: stepKind, what: opt(str) })),
  planDone: opt(int),
  planOf: opt(int),
  tool: opt(lit('run', 'edit', 'write', 'read', 'fetch', 'other', 'plan', 'reach', 'computer')),
  pendingId: opt(id),
  endedAt: opt(num),
  files: opt(int),
});
export const LiveSet = obj({ machineId: id, machine: str, at: num, threads: arr(LiveThread) });
export const PushMessage = tagged<P.PushMessage>('t', {
  alert: obj({ t: lit('alert'), alert: Alert, agent: str, machine: str, machineId: id, sent: num }),
  gone: obj({ t: lit('gone'), alertId: id, threadId: id, machineId: id, sent: num }),
  live: obj({ t: lit('live'), live: LiveSet, sent: num }),
});
const empty = obj({});

export const PUSH_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'push.register': { params: obj({ service, token: str, key: str, live: opt(bool) }), reply: PushMine },
  'push.unregister': { params: empty, reply: PushMine },
  'push.get': { params: empty, reply: PushMine },
  'push.devices': { params: empty, reply: PushState },
  'live.get': { params: empty, reply: LiveSet },
};
export const PUSH_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { push: obj({ push: PushState }), live: obj({ live: LiveSet }) };
export const PUSH_OBJECTS = { PushMine, PushState, PushMessage, LiveSet } as const;

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { mine: Same<Of<typeof PushMine>, P.PushMine>; state: Same<Of<typeof PushState>, P.PushState> } = {
  mine: true,
  state: true,
};
void sameShapes;
