// A file a reply points to (PROTOCOL-2.md, round 9): the runtime checks of `thread.file`. Not in the first script: the
// MockEngine does not check its params, and the engine does; they load with the tests that merge them over schema.ts.
import type * as P from './types';
import { int, obj, str, id, type Check } from './schema';

export const REPLY_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'thread.file': { params: obj({ threadId: id, path: str, from: int, limit: int }), reply: obj({ data: str, total: int, mime: str, name: str, path: str }) },
};
