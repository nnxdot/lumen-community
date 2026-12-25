// The account (docs/ACCOUNT.md): the runtime checks of its replies, its event and its objects. Not in the first
// script: they load with the tests that merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import { banners, type Command } from '../account/profile';
import { businessParams, businessReply } from '../business/model';
import type * as P from './types';
import { arr, bool, int, oneOf, lit, num, obj, opt, str, type Check } from './schema';

const identity = obj({ name: str, handle: str, avatar: str, banner: lit(...banners), bannerImage: opt(str), bio: str, status: str, expires: int });
const sharing = { top: opt(bool), total: bool, daily: bool, agents: bool };
export const profileParams = obj({
  outside: opt(bool),
  since: int,
  command: oneOf<Command>(
    obj({ op: lit('get') }),
    obj({ op: lit('save'), identity, revision: opt(str) }),
    obj({ op: lit('publish'), revision: str, named: opt(bool), live: opt(bool), ...sharing }),
    obj({ op: lit('unpublish', 'delete'), revision: str }),
  ),
});
export const profileReply = obj({
  named: opt(bool), live: opt(bool), liveHere: opt(bool), liveOutside: opt(bool), updated: opt(int),
  outsideEnabled: opt(bool),
  pro: bool, revision: opt(str), identity: opt(identity), link: opt(str), sharing: opt(obj(sharing)),
  activity: opt(obj({ top: opt(arr(str)), day: int, days: arr(int), total: int, agents: arr(obj({ name: str, tokens: int })) })),
});

const problem = lit('unreachable', 'not-a-service', 'refused', 'too-many', 'ended', 'denied', 'expired', 'full', 'provider');
export const FoundComputer = obj({
  entryId: str,
  at: num,
  locked: bool,
  name: opt(str),
  os: opt(str),
  relay: opt(obj({ address: str, hostId: str })),
  self: bool,
  joined: bool,
});
const os = lit('android', 'ios', 'mac', 'windows', 'linux');
export const Statement = obj({
  v: num,
  set: str,
  kind: lit('add', 'remove', 'name', 'key'),
  member: obj({ id: str, kind: lit('device', 'computer'), name: str, os: opt(os), key: opt(str), tokenHash: opt(str), machine: opt(str), pq: opt(str) }),
  by: str,
  at: num,
  keep: opt(arr(str)),
  sig: opt(str),
  pqsig: opt(str),
});
export const AccountJoin = obj({
  id: str,
  at: num,
  expiresAt: num,
  state: lit('asks', 'elsewhere', 'waiting', 'typing', 'signing', 'confirm', 'ended'),
  name: opt(str),
  os: opt(os),
  confirm: opt(str),
  sign: opt(Statement),
  why: opt(lit('digits', 'expired', 'refused', 'ended', 'mismatch')),
});
export const AccountAsk = obj({ id: str, kind: lit('computer', 'phone'), code: str, at: num, expiresAt: num });
export const AccountState = obj({
  service: opt(str),
  signedIn: opt(obj({ login: str, provider: str, since: num, business: opt(bool), founder: opt(bool) })),
  signingIn: opt(obj({ userCode: str, verifyAt: str, expiresAt: num })),
  listed: bool,
  computers: arr(FoundComputer),
  asks: arr(AccountAsk),
  asking: opt(obj({ entryId: str, code: str, expiresAt: num })),
  problem: opt(problem),
  joins: opt(arr(AccountJoin)),
  builtIn: opt(bool),
});
const empty = obj({});
const m = (params: Check<unknown>) => ({ params, reply: AccountState as Check<unknown> });

export const ACCOUNT_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'account.get': m(empty),
  'account.signin': m(obj({ service: opt(str) })),
  'account.signin.cancel': m(empty),
  'account.signout': m(obj({ everywhere: opt(bool) })),
  'account.delete': m(empty),
  'account.list': m(obj({ listed: bool })),
  'account.profile': { params: profileParams, reply: profileReply },
  'account.business': { params: businessParams, reply: businessReply },
  'account.refresh': m(empty),
  'account.ask': m(obj({ entryId: str })),
  'account.ask.cancel': m(empty),
  'account.answer': m(obj({ id: str, show: bool })),
  'account.join.start': m(obj({ id: str })),
  'account.join.approve': m(obj({ id: str, digits: str })),
  'account.join.signed': m(obj({ id: str, sig: str, pqsig: opt(str) })),
  'account.join.refuse': m(obj({ id: str })),
  'account.join.dismiss': m(obj({ id: str })),
};
export const ACCOUNT_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { account: obj({ account: AccountState }) };
export const ACCOUNT_OBJECTS = { AccountState, FoundComputer } as const;

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { state: Same<Of<typeof AccountState>, P.AccountState>; computer: Same<Of<typeof FoundComputer>, P.FoundComputer>; ask: Same<Of<typeof AccountAsk>, P.AccountAsk> } = {
  state: true,
  computer: true,
  ask: true,
};
void sameShapes;
