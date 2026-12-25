// Lumi and bots (docs/BOTS.md): the runtime checks of their methods, events and objects. Not in the first script: the
// MockEngine does not check these methods' params, and the engine does; they load with the tests that merge them
// over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, BotNote, id, int, lit, num, obj, opt, str, type Check } from './schema';

const access = lit('plan', 'acceptEdits', 'auto', 'fullAccess');
export const BotFace = obj({ blot: opt(str), color: str, initials: str, picture: opt(id) });
export const BotCaps = obj({ hour: int, day: int });
export const BotWatch = obj({
  scope: lit('none', 'all', 'projects', 'threads'),
  projectIds: opt(arr(id)),
  threadIds: opt(arr(id)),
  needs: bool,
  fails: bool,
  finishes: bool,
  limitPct: opt(int),
});
export const BotTalk = obj({ quick: bool, pickModel: bool, sayWorking: bool, stuckAfter: int, lumenOff: opt(bool), reachOthers: opt(lit('off', 'read', 'full')) });
export const BotSearchHit = obj({ botId: id, threadId: opt(id), entryId: opt(id), file: opt(str), at: num, snippet: str });
export const Bot = obj({
  id,
  name: str,
  face: BotFace,
  agentId: str,
  model: opt(str),
  effort: opt(str),
  brief: str,
  access,
  caps: BotCaps,
  on: bool,
  watch: BotWatch,
  threadId: id,
  earlier: opt(arr(id)),
  lumi: opt(bool),
  createdAt: num,
  order: int,
  run: lit('idle', 'working', 'waiting', 'failed'),
  runsHour: int,
  runsDay: int,
  pendingId: opt(id),
  unread: opt(bool),
  last: opt(obj({ text: str, at: num, by: lit('you', 'bot', 'line') })),
  talk: opt(BotTalk),
  secret: opt(obj({ id, name: str, purpose: str })),
  unreadCount: opt(int),
  stuckSince: opt(num),
});
export const BotsState = obj({ bots: arr(Bot), paused: bool });
export const BotActivity = obj({
  id,
  botId: id,
  at: num,
  tool: str,
  outcome: lit('ok', 'refused', 'failed'),
  refused: opt(lit('level', 'above', 'not-asked', 'onward', 'asks-used', 'calls-used', 'busy', 'off', 'cap', 'not-found', 'bad', 'not-started', 'denied', 'unreachable', 'never')),
  jobThreadId: id,
  jobEntryId: opt(id),
  kind: lit('chat', 'mention', 'asked', 'channel', 'hook', 'schedule'),
  threadId: opt(id),
  args: opt(str),
  // r13-bots: the richer log.
  what: opt(lit('call', 'told', 'job', 'saw', 'set')),
  jobId: opt(id),
  note: opt(BotNote),
  said: opt(str),
  ms: opt(int),
  agentId: opt(str),
  usd: opt(num),
  tokens: opt(int),
  calls: opt(int),
  stopped: opt(bool),
  set: opt(obj({ field: lit('on', 'agent', 'model', 'access', 'watch', 'caps'), from: str, to: str })),
});
const sendReply = obj({ started: bool, refused: opt(lit('off', 'paused', 'hour', 'day', 'busy', 'agent')) });
const botReply = obj({ bot: Bot });
const empty = obj({});
const put = obj({
  id: opt(id),
  name: opt(str),
  face: opt(BotFace),
  agentId: opt(str),
  model: opt(str),
  effort: opt(str),
  brief: opt(str),
  access: opt(access),
  caps: opt(BotCaps),
  on: opt(bool),
  watch: opt(BotWatch),
  order: opt(int),
  talk: opt(BotTalk),
});

export const BOTS_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'bots.get': { params: obj({ peek: opt(bool) }), reply: BotsState },
  'bots.put': { params: put, reply: botReply },
  'bots.remove': { params: obj({ id }), reply: empty },
  'bots.pause': { params: obj({ paused: bool }), reply: BotsState },
  'bot.send': { params: obj({ id, text: str, attachments: opt(arr(id)) }), reply: sendReply },
  'bot.mention': { params: obj({ aside: opt(id), botId: id, threadId: id, text: str }), reply: sendReply },
  'bot.fresh': { params: obj({ id }), reply: botReply },
  'bot.activity': { params: obj({ id, before: opt(num), limit: int }), reply: obj({ activity: arr(BotActivity), more: bool }) },
  'bot.search': { params: obj({ id: opt(id), query: str, limit: opt(int) }), reply: obj({ hits: arr(BotSearchHit) }) },
  'bot.secret': { params: obj({ id, askId: id, value: opt(str) }), reply: empty },
  'bot.say': { params: obj({ id, text: str }), reply: sendReply },
  'bot.call': { params: obj({ id, since: num }), reply: empty },
};
export const BOTS_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  bot: botReply,
  bots: obj({ bots: BotsState }),
  'bot.activity': obj({ activity: BotActivity }),
};
export const BOTS_OBJECTS = { Bot, BotFace, BotWatch, BotsState, BotActivity, BotTalk, BotSearchHit } as const;

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { bot: Same<Of<typeof Bot>, P.Bot>; activity: Same<Of<typeof BotActivity>, P.BotActivity>; state: Same<Of<typeof BotsState>, P.BotsState> } = {
  bot: true,
  activity: true,
  state: true,
};
void sameShapes;
