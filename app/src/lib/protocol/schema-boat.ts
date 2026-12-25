// Round 26, lane boat: the runtime checks of the built-in add-on boat's state and methods (types-boat.ts). Not in the
// first script: schema.ts lists the methods as `memo`; the boat store checks what it hears with `boatState`, and the
// tests merge BOAT_METHODS over METHODS.
import type * as P from './types';
import { arr, bool, dict, num, obj, opt, str, check, type Check } from './schema';
import type { BoatState as BoatStateT } from './types-boat';

const empty = obj({});
export const BoatSandbox = obj({
  id: str,
  name: str,
  state: str,
  running: bool,
  size: opt(str),
  vcpu: opt(num),
  memoryGb: opt(num),
  since: opt(num),
  createdAt: opt(num),
  stoppedAt: opt(num),
  stopsAt: opt(num),
  keptUntil: opt(num),
  dollars: opt(num),
  desktop: opt(bool),
  threads: opt(arr(str)),
});
export const BoatState = obj({
  on: bool,
  off: opt(arr(str)),
  found: bool,
  readAt: opt(num),
  problem: opt(str),
  sandboxes: arr(BoatSandbox),
  threads: dict(str),
  steps: dict(dict(str)),
  opens: dict(dict(str)),
  plan: opt(obj({ hours: num, remaining: num, resetsAt: opt(num) })),
  walletDollars: opt(num),
  month: opt(obj({ used: num, of: opt(num), resetsAt: opt(num) })),
  device: opt(str),
});

export const BOAT_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'addon.boat': { params: empty, reply: BoatState },
  'addon.boat.activity': { params: obj({ id: str, threadId: str }), reply: obj({ command: opt(str), line: opt(str) }) },
  'addon.boat.refresh': { params: empty, reply: empty },
  'addon.boat.desktop': { params: obj({ id: str }), reply: empty },
  'addon.boat.stop': { params: obj({ id: str }), reply: empty },
};

/** What the engine said, as the state, or `null` when it isn't one (leniently: a newer engine's fields pass). */
export function readBoat(v: unknown): BoatStateT | null {
  return check(BoatState, v, false).length ? null : (v as BoatStateT);
}
