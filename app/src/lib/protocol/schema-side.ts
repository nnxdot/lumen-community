// Side chats, second opinions and gists (PROTOCOL-2.md, round 9): the runtime checks of their methods and events. Not in
// the first script: the tests merge them over schema.ts's METHODS and EVENTS.
import type * as P from './types';
import { arr, bool, id, obj, opt, str, ThreadShell, type Check } from './schema';

const empty = obj({});
const side = obj({ side: ThreadShell });

export const SIDE_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'side.open': { params: obj({ threadId: id, fresh: opt(bool) }), reply: side },
  'side.list': { params: obj({ threadId: id }), reply: obj({ sides: arr(ThreadShell) }) },
  'side.opinion': { params: obj({ threadId: id, entryId: opt(id), agentId: opt(str), model: opt(str) }), reply: side },
  'side.remove': { params: obj({ id }), reply: empty },
  'thread.gist': { params: obj({ id, public: opt(bool) }), reply: obj({ url: str, public: bool, updated: opt(bool) }) },
};
export const SIDE_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  side: obj({ threadId: id, side: ThreadShell }),
  'side.gone': obj({ threadId: id, id }),
};
