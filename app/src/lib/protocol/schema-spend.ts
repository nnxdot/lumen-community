// Spend and budgets (PROTOCOL-2.md, round 9 lane spend): the runtime checks of `spend.*`, the `spend` event and their
// objects. Not in the first script: the MockEngine does not check these methods' params, and the engine does; they
// load with the tests that merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

const sum = { usd: num, replies: int, priced: int, input: int, output: int, cacheRead: int, cacheWrite: int };
export const SpendSum = obj(sum);
const SpendRow = obj({ key: str, ...sum });
const SpendDay = obj({ day: num, ...sum });
const level = lit('ok', 'warn', 'over');
const unit = lit('usd', 'tokens');
export const Budget = obj({ projectId: opt(id), usd: num, spent: num, level, unit: opt(unit), tokens: opt(int), spentTokens: opt(int) });
// r29-spending (Sam's 132): the use outside Lumen, from the agents' own histories (types-spend-outside.ts).
const series = obj({ key: str, usd: arr(num), tokens: arr(int) });
const OutsideSum = obj({ ...sum, worked: num, unpriced: int });
const OutsideRange = obj({ sum: OutsideSum, agents: arr(obj({ key: str, ...sum, worked: num, unpriced: int })), models: arr(obj({ key: str, ...sum, worked: num, unpriced: int })) });
export const SpendOutside = obj({
  on: bool,
  reading: opt(bool),
  readAt: opt(num),
  sources: arr(obj({ agent: str, files: int, money: bool })),
  month: OutsideRange,
  day: OutsideRange,
  days30: OutsideRange,
  days90: OutsideRange,
  daily: obj({ start: num, days: int, agents: arr(series), replies: arr(int) }),
  hourly: obj({ start: num, hours: int, agents: arr(series), totals: arr(SpendRow), replies: arr(int) }),
});
export const SpendReport = obj({
  start: num,
  end: num,
  now: num,
  month: SpendSum,
  today: SpendSum,
  days: arr(SpendDay),
  projects: arr(SpendRow),
  agents: arr(SpendRow),
  models: arr(SpendRow),
  threads: arr(SpendRow),
  forecast: opt(obj({ usd: num, perDay: num })),
  budgets: arr(Budget),
  recent: opt(obj({ day: SpendSum, days30: SpendSum, days90: SpendSum })),
  trend: opt(obj({ start: num, days: int, projects: arr(obj({ key: str, usd: arr(num), tokens: arr(int) })), agents: arr(obj({ key: str, usd: arr(num), tokens: arr(int) })) })),
  daily: opt(obj({ start: num, days: int, agents: arr(obj({ key: str, usd: arr(num), tokens: arr(int) })), replies: arr(int) })),
  hourly: opt(obj({ start: num, hours: int, agents: arr(obj({ key: str, usd: arr(num), tokens: arr(int) })), totals: arr(SpendRow), replies: arr(int) })),
  outside: opt(SpendOutside),
});
export const ThreadSpend = obj({
  threadId: id,
  all: SpendSum,
  today: SpendSum,
  month: SpendSum,
  models: arr(SpendRow),
  first: opt(num),
  estimate: opt(obj({ usd: num, samples: int, from: lit('thread', 'project') })),
  session: opt(str),
  stop: opt(str),
});
const empty = obj({});

export const SPEND_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'spend.get': { params: empty, reply: SpendReport },
  'spend.thread': { params: obj({ threadId: id }), reply: ThreadSpend },
  'spend.budget': { params: obj({ projectId: opt(id), usd: num, unit: opt(unit), tokens: opt(int) }), reply: obj({ budgets: arr(Budget) }) },
  'spend.outside': { params: obj({ on: bool }), reply: obj({ on: bool }) },
};
export const SPEND_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  spend: obj({ threadId: opt(id), crossed: opt(obj({ projectId: opt(id), level, spent: num, usd: num, unit: opt(unit), tokens: opt(int), spentTokens: opt(int) })) }),
};
export const SPEND_OBJECTS = { SpendReport, ThreadSpend, Budget } as const;

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { report: Same<Of<typeof SpendReport>, P.SpendReport>; thread: Same<Of<typeof ThreadSpend>, P.ThreadSpend>; budget: Same<Of<typeof Budget>, P.Budget> } = {
  report: true,
  thread: true,
  budget: true,
};
void sameShapes;
