// Updates (docs/UPDATES.md): the runtime checks of their methods, their event and their objects. Not in the first
// script: the MockEngine does not check these methods' params, and the engine does; they load with the tests that
// merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { bool, int, lit, num, obj, opt, str, type Check } from './schema';

const isTrue: Check<true> = (v, p, c) => {
  if (v !== true) c.errors.push(`${p}: expected true or nothing, got ${JSON.stringify(v)}`);
};

const updatePhase = lit('idle', 'checking', 'downloading', 'ready', 'installing', 'failed');
export const UpdateOffer = obj({ version: str, build: int, notes: str, staged: opt(isTrue), size: int });
export const UpdateState = obj({
  channel: opt(lit('stable', 'beta')),
  setUp: bool,
  carrier: lit('app', 'engine'),
  version: str,
  build: int,
  auto: bool,
  first: bool,
  phase: updatePhase,
  offer: opt(UpdateOffer),
  stagedShare: opt(int),
  checkedAt: opt(num),
  error: opt(str),
  changed: opt(obj({ fromBuild: int, version: str, build: int, notes: str })),
  wentBack: opt(obj({ from: int, to: int, at: num })),
  restartAsked: opt(num),
  // Build 16: the app's download so far, while it downloads.
  progress: opt(obj({ done: int, total: opt(int) })),
});
export const UpdateDownload = obj({ version: str, build: int, notes: str, url: str, sha256: str, size: int, signature: str, format: str });
const empty = obj({});

export const UPDATE_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'update.get': { params: empty, reply: UpdateState },
  'update.set': { params: obj({ channel: opt(lit('stable', 'beta')), auto: opt(bool), first: opt(bool), restart: opt(bool) }), reply: UpdateState },
  'update.check': { params: empty, reply: UpdateState },
  'update.apply': { params: empty, reply: UpdateState },
  'update.seen': { params: empty, reply: UpdateState },
  'update.report': { params: obj({ build: int, phase: updatePhase, error: opt(str), progress: opt(obj({ done: int, total: opt(int) })) }), reply: UpdateState },
  'update.download': { params: obj({ format: str }), reply: UpdateDownload },
};
export const UPDATE_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { update: obj({ update: UpdateState }) };
export const UPDATE_OBJECTS = { UpdateState, UpdateOffer, UpdateDownload };
