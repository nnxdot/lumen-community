// Round 28 (lane review, Sam's 111): the runtime checks of `review.board` and `review.link`. Not in the first script:
// they load with the tests that merge them over schema.ts's METHODS and OBJECTS.
import type * as P from './types';
import { arr, id, int, lit, num, obj, opt, str, bool, type Check } from './schema';
import { IssueRow, PrRow } from './schema-github';

const kind = lit('dependabot', 'code', 'secret');
const check = obj({ name: str, state: lit('passing', 'failing', 'pending', 'skipped'), workflow: opt(str), url: opt(str) });
const at = { repo: str, projectId: opt(id) };
export const BoardRepo = obj({ ...at, health: lit('passing', 'failing', 'pending', 'unknown'), branch: opt(str), error: opt(str) });
// A row as gh.prs and gh.issues give it, with what Review adds; checked as one object (the row's own fields and these).
const both = <A, B>(a: Check<A>, b: Check<B>, keys: string[]): Check<A & B> => (v, p, c) => {
  if (!v || typeof v !== 'object' || Array.isArray(v)) return void a(v, p, c);
  const o = Object.entries(v as Record<string, unknown>);
  a(Object.fromEntries(o.filter(([k]) => !keys.includes(k))), p, c);
  b(Object.fromEntries(o.filter(([k]) => keys.includes(k))), p, c);
};
export const BoardPr = both(PrRow, obj({ ...at, why: lit('mine', 'asked', 'agent', 'other'), failing: opt(arr(check)) }), ['repo', 'projectId', 'why', 'failing']);
export const BoardIssue = both(IssueRow, obj({ ...at, threadId: opt(id) }), ['repo', 'projectId', 'threadId']);
export const BoardAlert = obj({
  ...at,
  kind,
  number: int,
  title: str,
  level: lit('critical', 'high', 'medium', 'low', 'none'),
  package: opt(str),
  range: opt(str),
  fixedIn: opt(str),
  path: opt(str),
  url: str,
  at: num,
  threadId: opt(id),
});
const page = obj({ repo: str, prs: bool, after: str });
export const ReviewBoard = obj({
  next: opt(arr(page)),
  at: num,
  login: opt(str),
  repos: arr(BoardRepo),
  prs: arr(BoardPr),
  issues: arr(BoardIssue),
  alerts: arr(BoardAlert),
  gaps: opt(arr(obj({ repo: str, kind, why: lit('scope', 'off', 'failed') }))),
  reading: opt(bool),
});

export const REVIEW_BOARD_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'review.board': { params: obj({ fresh: opt(bool), page: opt(page) }), reply: ReviewBoard },
  'review.link': { params: obj({ repo: str, kind: lit('issue', 'alert'), number: int, alert: opt(kind), threadId: opt(id) }), reply: obj({}) },
};
export const REVIEW_BOARD_OBJECTS = { ReviewBoard } as const;
// Round 29: a read behind the kept board ended.
export const REVIEW_BOARD_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  'review.board': obj({ board: opt(ReviewBoard), error: opt(obj({ code: lit('bad-request', 'unauthorized', 'not-found', 'conflict', 'unavailable', 'internal'), message: str })) }),
};
