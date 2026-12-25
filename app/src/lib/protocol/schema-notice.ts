// Answering from a notice (docs/NOTIFY.md, round 9): `pending.get`, a request or a question that waits, read without
// opening its thread. Not in the first script (the shell calls it, the page never does); the tests merge it over
// schema.ts's.
import type * as P from './types';
import { Pending, id, obj, type Check } from './schema';

export const NOTICE_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'pending.get': { params: obj({ id }), reply: obj({ pending: Pending }) },
};
