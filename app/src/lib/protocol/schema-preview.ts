// The Preview pane (docs/PREVIEW.md): the runtime checks of its methods, events and objects. Not in the first script:
// the MockEngine does not check these methods' params, and the engine does; they load with the tests that merge them
// over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

const strOrNull: Check<string | null> = (v, p, c) => {
  if (v !== null && typeof v !== 'string') c.errors.push(`${p}: expected a string or null`);
};
const pair: Check<[string, string]> = (v, p, c) => {
  if (!Array.isArray(v) || v.length !== 2 || typeof v[0] !== 'string' || typeof v[1] !== 'string') c.errors.push(`${p}: expected [name, value]`);
};
const headers = arr(pair);

export const ThreadPreview = obj({ url: opt(str), by: lit('agent', 'person'), at: num, noticed: opt(arr(str)) });
export const PreviewCheck = obj({ state: lit('none', 'ok', 'down', 'refused'), url: opt(str), reason: opt(str) });
const empty = obj({});

export const PREVIEW_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'preview.set': { params: obj({ threadId: id, url: strOrNull }), reply: obj({ preview: ThreadPreview }) },
  'preview.check': { params: obj({ threadId: id, url: opt(str) }), reply: PreviewCheck },
  'preview.open': { params: obj({ threadId: id }), reply: obj({ forwardId: id, origin: opt(str), check: PreviewCheck }) },
  'preview.close': { params: obj({ id }), reply: empty },
  'preview.fetch': {
    params: obj({ forwardId: id, method: str, path: str, headers, body: opt(str) }),
    reply: obj({ status: int, headers, body: str, more: opt(id) }),
  },
  'preview.more': { params: obj({ id }), reply: obj({ body: str, more: opt(id) }) },
  'preview.ws.open': { params: obj({ forwardId: id, path: str, protocols: opt(arr(str)), headers }), reply: obj({ socketId: id, protocol: opt(str) }) },
  'preview.ws.send': { params: obj({ socketId: id, text: opt(str), data: opt(str) }), reply: empty },
  'preview.ws.close': { params: obj({ socketId: id }), reply: empty },
  'preview.watch': { params: obj({ threadId: id, on: bool }), reply: empty },
};
export const PREVIEW_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  'preview.ws.message': obj({ socketId: id, text: opt(str), data: opt(str) }),
  'preview.ws.closed': obj({ socketId: id, code: opt(int), reason: opt(str) }),
  'preview.changed': obj({ threadId: id }),
};
export const PREVIEW_OBJECTS = { ThreadPreview, PreviewCheck } as const;

// Compile-time: each check describes its hand-written type.
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Of<C> = C extends { __t?: [infer X] } ? X : never;
const sameShapes: { preview: Same<Of<typeof ThreadPreview>, P.ThreadPreview>; check: Same<Of<typeof PreviewCheck>, P.PreviewCheck> } = {
  preview: true,
  check: true,
};
void sameShapes;
