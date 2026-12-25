// r27-computer (COMPUTER.md): the runtime checks of using the computer: its methods, its event and its objects. Not in
// the first script; they load with the tests that merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import type * as C from './types-computer';
import { arr, bool, id, lit, num, obj, opt, str, type Check } from './schema';

const time = num;

const access = lit('plan', 'acceptEdits', 'auto', 'fullAccess');
const perm = lit('allowed', 'notYet', 'notNeeded');
export const NeverApp = obj({ name: str, bundleId: opt(str) });
export const ComputerUse = obj({ on: bool, level: opt(access), alwaysAsk: opt(bool), never: arr(NeverApp), alwaysApps: opt(arr(str)) });
export const ComputerOverride = obj({ threadId: opt(id), botId: opt(id), level: opt(access), alwaysAsk: opt(bool) });
const step = obj({ text: str, state: lit('done', 'now', 'failed'), at: time });
const bounds = obj({ x: num, y: num, width: num, height: num });
export const ComputerLive = obj({
  threadId: id,
  entryId: opt(id),
  agentId: str,
  who: str,
  botId: opt(id),
  app: str,
  bounds: opt(bounds),
  level: access,
  startedAt: time,
  steps: arr(step),
  picture: opt(str),
  endedAt: opt(time),
});
export const ComputerState = obj({
  use: ComputerUse,
  perms: obj({ accessibility: perm, screen: perm, asksAs: opt(str) }),
  driver: obj({ present: bool, version: opt(str), running: bool, limit: opt(lit('noDisplay', 'waylandGnome', 'waylandKde', 'wayland')) }),
  overrides: opt(arr(ComputerOverride)),
  live: opt(arr(ComputerLive)),
  done: opt(arr(ComputerLive)),
});
export const ComputerAsk = obj({ app: str, computer: str, level: access, more: opt(bool), alwaysAsk: opt(bool), why: opt(str), bot: opt(str) });
const empty = obj({});

export const COMPUTER_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'computer.get': { params: empty, reply: ComputerState },
  'computer.set': {
    params: obj({ on: opt(bool), level: opt(lit('plan', 'acceptEdits', 'auto', 'fullAccess', '')), alwaysAsk: opt(bool), never: opt(arr(NeverApp)), alwaysApps: opt(arr(str)), threadId: opt(id), botId: opt(id) }),
    reply: ComputerState,
  },
  'computer.stop': { params: obj({ threadId: opt(id) }), reply: empty },
  'computer.perm': { params: obj({ which: lit('accessibility', 'screen') }), reply: empty },
};
export const COMPUTER_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  computer: obj({ computer: ComputerState }),
};
export const COMPUTER_OBJECTS = { ComputerState, ComputerAsk } as const;

// Compile-time: each check describes its hand-written type.
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Of<Ch> = Ch extends { __t?: [infer X] } ? X : never;
const sameShapes: { state: Same<Of<typeof ComputerState>, C.ComputerState>; ask: Same<Of<typeof ComputerAsk>, C.ComputerAsk> } = {
  state: true,
  ask: true,
};
void sameShapes;
