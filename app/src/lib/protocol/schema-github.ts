// Branches, stashes, history, conflicts and GitHub (docs/GITHUB.md): the runtime checks of their methods, events and
// objects. Not in the first script: they load with the tests that merge them over schema.ts's METHODS, EVENTS and
// OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

const time = num;
const empty = obj({});
const place = { threadId: opt(id), projectId: opt(id), repo: opt(str) };
const Place = obj(place);
const DiffLine = obj({ kind: lit('hunk', 'context', 'add', 'del'), old: opt(int), new: opt(int), text: str });
const FileDiff = obj({ lines: arr(DiffLine), total: int });
const checks = lit('none', 'pending', 'passing', 'failing');
const review = lit('approved', 'changes', 'required', 'none');
const listState = lit('open', 'closed', 'merged', 'done', 'all');

export const BranchInfo = obj({
  name: str,
  current: bool,
  remote: bool,
  at: time,
  subject: str,
  upstream: opt(str),
  gone: opt(bool),
  against: opt(str),
  ahead: int,
  behind: int,
  threadId: opt(id),
});
export const Stash = obj({ id: str, index: int, message: str, at: time, branch: opt(str), files: arr(str) });
const graph = { id: str, short: str, subject: str, at: time, author: str, parents: arr(str), refs: opt(arr(str)) };
export const GraphCommit = obj(graph);
const CommitFile = obj({ path: str, from: opt(str), status: lit('added', 'modified', 'deleted', 'renamed'), add: int, del: int, binary: opt(bool) });
export const CommitPage = obj({ ...graph, body: opt(str), committedAt: opt(time), files: arr(CommitFile), moreFiles: opt(int) });
const ConflictPart = obj({ same: opt(arr(str)), ours: opt(arr(str)), theirs: opt(arr(str)), base: opt(arr(str)) });
const ConflictFile = obj({ path: str, seen: str, parts: arr(ConflictPart), conflicts: int, why: opt(str) });
export const Conflicts = obj({ op: opt(lit('merge', 'rebase', 'cherry-pick', 'revert')), theirs: opt(str), ours: opt(str), files: arr(ConflictFile) });
const pick = lit('ours', 'theirs', 'both', 'base');
const row = {
  number: int,
  title: str,
  state: lit('open', 'draft', 'merged', 'closed'),
  author: str,
  head: str,
  base: str,
  at: time,
  url: str,
  checks,
  review,
  comments: int,
  add: int,
  del: int,
  threadId: opt(id),
  tags: opt(arr(obj({ name: str, color: opt(str) }))),
};
export const PrRow = obj(row);
const PrEvent = obj({ kind: lit('comment', 'review', 'commit'), at: time, author: str, body: opt(str), review: opt(review), short: opt(str) });
export const PrPage = obj({
  ...row,
  repo: str,
  body: opt(str),
  createdAt: time,
  mergeable: lit('yes', 'conflicts', 'checking'),
  checkRuns: arr(obj({ name: str, state: lit('passing', 'failing', 'pending', 'skipped'), workflow: opt(str), url: opt(str) })),
  files: arr(obj({ path: str, add: int, del: int })),
  events: arr(PrEvent),
  lineComments: opt(arr(obj({ path: str, line: opt(int), author: str, at: time, body: str }))),
  mine: opt(bool),
});
export const PrWatch = obj({ number: int, tellAgent: bool, mergeWhenGreen: bool, since: time, looked: opt(time), checks: opt(checks), problem: opt(str) });
const issue = { number: int, title: str, open: bool, author: str, at: time, url: str, comments: int, labels: opt(arr(str)), tags: opt(arr(obj({ name: str, color: opt(str) }))) };
export const IssueRow = obj(issue);
export const IssuePage = obj({ ...issue, repo: str, body: opt(str), createdAt: time, events: arr(PrEvent) });
export const RepoPage = obj({
  repo: str,
  url: str,
  description: opt(str),
  private: bool,
  defaultBranch: opt(str),
  stars: int,
  forks: int,
  openIssues: int,
  openPrs: int,
  language: opt(str),
  pushedAt: opt(time),
  readme: opt(str),
});
const GhSignIn = obj({ id, state: lit('starting', 'waiting', 'signed-in', 'failed', 'timed-out', 'cancelled'), code: opt(str), url: opt(str), words: opt(str), why: opt(lit('denied', 'expired', 'network', 'unknown')) });
export const GhStatus = obj({ gh: lit('ready', 'missing', 'signed-out'), login: opt(str), signIn: opt(GhSignIn), via: opt(lit('lumen', 'gh', 'unknown')) });
const machine = obj({ machineId: opt(id) });
const stashes = obj({ stashes: arr(Stash) });

export const GITHUB_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'git.branchList': { params: obj({ ...place, currentOnly: opt(bool) }), reply: obj({ branches: arr(BranchInfo), default: opt(str), worktree: opt(bool), dirty: int }) },
  'git.switch': { params: obj({ ...place, branch: str, create: opt(bool), from: opt(str), stay: opt(bool) }), reply: empty },
  'git.stashes': { params: Place, reply: stashes },
  'git.stash': { params: obj({ ...place, action: lit('push', 'apply', 'pop', 'drop'), id: opt(str), message: opt(str) }), reply: stashes },
  'git.history': { params: obj({ ...place, limit: int, skip: opt(int), all: opt(bool), rev: opt(str) }), reply: obj({ commits: arr(GraphCommit), more: bool }) },
  'git.show': { params: obj({ ...place, id: str }), reply: obj({ commit: CommitPage }) },
  'git.showFile': { params: obj({ ...place, id: str, path: str }), reply: FileDiff },
  'git.conflicts': { params: Place, reply: Conflicts },
  'git.resolve': { params: obj({ ...place, path: str, seen: str, picks: opt(arr(pick)), text: opt(str), side: opt(pick) }), reply: Conflicts },
  'git.mergeEnd': { params: obj({ ...place, end: lit('continue', 'abort') }), reply: empty },
  'gh.prs': { params: obj({ ...place, state: listState, limit: int, after: opt(str) }), reply: obj({ repo: str, next: opt(str), prs: arr(PrRow) }) },
  'gh.pr': { params: obj({ ...place, number: int }), reply: obj({ pr: PrPage }) },
  'gh.prFile': { params: obj({ ...place, number: int, path: str }), reply: FileDiff },
  'gh.prAct': {
    params: obj({ ...place, number: int, action: lit('comment', 'approve', 'request-changes', 'merge', 'ready'), body: opt(str), method: opt(lit('squash', 'merge', 'rebase')) }),
    reply: empty,
  },
  'gh.issues': { params: obj({ ...place, state: listState, limit: int, after: opt(str) }), reply: obj({ repo: str, next: opt(str), issues: arr(IssueRow) }) },
  'gh.issue': { params: obj({ ...place, number: int }), reply: obj({ issue: IssuePage }) },
  'gh.issueComment': { params: obj({ ...place, number: int, body: str }), reply: empty },
  'gh.repo': { params: Place, reply: obj({ repo: RepoPage }) },
  'gh.image': { params: obj({ url: str }), reply: obj({ mime: str, data: str }) },
  'gh.peek': {
    params: obj({ refs: arr(obj({ repo: str, number: opt(int) })) }),
    reply: obj({ items: arr(obj({ repo: str, number: opt(int), kind: lit('pr', 'issue', 'repo', 'none'), state: opt(lit('open', 'draft', 'merged', 'closed')), title: opt(str) })) }),
  },
  'gh.status': { params: machine, reply: GhStatus },
  'gh.signIn': { params: machine, reply: GhStatus },
  'gh.signInCancel': { params: machine, reply: GhStatus },
  'gh.signOut': { params: machine, reply: GhStatus },
  'pr.watch': {
    params: obj({ threadId: id, off: opt(bool), number: opt(int), tellAgent: opt(bool), mergeWhenGreen: opt(bool) }),
    reply: obj({ watch: opt(PrWatch) }),
  },
};
export const GITHUB_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  github: obj({ machineId: id, status: GhStatus }),
};
export const GITHUB_OBJECTS = { BranchInfo, Stash, GraphCommit, CommitPage, PrRow, PrPage, PrWatch, IssueRow, IssuePage, RepoPage, GhStatus } as const;
