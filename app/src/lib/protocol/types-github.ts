// Branches, stashes, history, conflicts and GitHub (docs/GITHUB.md, round 9 lane github), written by hand from the
// contract. The runtime checks are in ./schema-github.ts, out of the first script.
import type { DiffLine, Id, Time } from './types';

/** Where a git or gh method works: a thread's checkout, or a project's folder. */
export interface GitPlace {
  threadId?: Id;
  projectId?: Id;
  /** Round 16 (ghlinks): any repository on GitHub, `owner/name`, for gh's methods (a GitHub link's page). */
  repo?: string;
}

export interface BranchInfo {
  name: string;
  current: boolean;
  remote: boolean;
  at: Time;
  subject: string;
  upstream?: string;
  gone?: boolean;
  /** What ahead and behind count against: its upstream, else the default branch. */
  against?: string;
  ahead: number;
  behind: number;
  /** A thread whose own worktree is on it. */
  threadId?: Id;
}
export interface BranchListReply {
  branches: BranchInfo[];
  default?: string;
  /** The place is a thread's own worktree, which stays on its branch. */
  worktree?: boolean;
  dirty: number;
}
export interface GitSwitchParams extends GitPlace {
  branch: string;
  create?: boolean;
  from?: string;
  stay?: boolean;
}

export interface Stash {
  id: string;
  index: number;
  message: string;
  at: Time;
  branch?: string;
  files: string[];
}
export interface GitStashParams extends GitPlace {
  action: 'push' | 'apply' | 'pop' | 'drop';
  id?: string;
  message?: string;
}

export interface GraphCommit {
  id: string;
  short: string;
  subject: string;
  at: Time;
  author: string;
  parents: string[];
  refs?: string[];
}
export interface GitHistoryParams extends GitPlace {
  limit: number;
  skip?: number;
  all?: boolean;
  rev?: string;
}
export interface CommitFile {
  path: string;
  from?: string;
  status: 'added' | 'modified' | 'deleted' | 'renamed';
  add: number;
  del: number;
  binary?: boolean;
}
export interface CommitPage extends GraphCommit {
  body?: string;
  committedAt?: Time;
  files: CommitFile[];
  moreFiles?: number;
}
export interface FileDiffReply {
  lines: DiffLine[];
  total: number;
}

export type StoppedOp = 'merge' | 'rebase' | 'cherry-pick' | 'revert';
export interface ConflictPart {
  same?: string[];
  ours?: string[];
  theirs?: string[];
  base?: string[];
}
export interface ConflictFile {
  path: string;
  seen: string;
  parts: ConflictPart[];
  conflicts: number;
  why?: string;
}
export interface ConflictsReply {
  op?: StoppedOp;
  theirs?: string;
  ours?: string;
  files: ConflictFile[];
}
export type ConflictPick = 'ours' | 'theirs' | 'both' | 'base';
export interface GitResolveParams extends GitPlace {
  path: string;
  seen: string;
  picks?: ConflictPick[];
  text?: string;
  side?: 'ours' | 'theirs';
}

export type PrStateG = 'open' | 'draft' | 'merged' | 'closed';
export type PrChecksG = 'none' | 'pending' | 'passing' | 'failing';
export type PrReview = 'approved' | 'changes' | 'required' | 'none';
export type PrListState = 'open' | 'closed' | 'merged' | 'done' | 'all';
export interface PrRow {
  number: number;
  title: string;
  state: PrStateG;
  author: string;
  head: string;
  base: string;
  at: Time;
  url: string;
  checks: PrChecksG;
  review: PrReview;
  comments: number;
  add: number;
  del: number;
  threadId?: Id;
  /** Round 17: its labels with their colours. */
  tags?: GhLabel[];
}
/** Round 17 (github): a label, its colour six hex digits as GitHub keeps it. */
export interface GhLabel {
  name: string;
  color?: string;
}
export interface PrCheck {
  name: string;
  state: 'passing' | 'failing' | 'pending' | 'skipped';
  workflow?: string;
  url?: string;
}
export interface PrEvent {
  kind: 'comment' | 'review' | 'commit';
  at: Time;
  author: string;
  body?: string;
  review?: PrReview;
  short?: string;
}
export interface PrLineComment {
  path: string;
  line?: number;
  author: string;
  at: Time;
  body: string;
}
export interface PrPage extends PrRow {
  repo: string;
  body?: string;
  createdAt: Time;
  mergeable: 'yes' | 'conflicts' | 'checking';
  checkRuns: PrCheck[];
  files: { path: string; add: number; del: number }[];
  events: PrEvent[];
  lineComments?: PrLineComment[];
  mine?: boolean;
}
export type PrAction = 'comment' | 'approve' | 'request-changes' | 'merge' | 'ready';
export interface GhPrActParams extends GitPlace {
  number: number;
  action: PrAction;
  body?: string;
  method?: 'squash' | 'merge' | 'rebase';
}

export interface PrWatch {
  number: number;
  tellAgent: boolean;
  mergeWhenGreen: boolean;
  since: Time;
  looked?: Time;
  checks?: PrChecksG;
  problem?: string;
}
export interface PrWatchParams {
  threadId: Id;
  off?: boolean;
  number?: number;
  tellAgent?: boolean;
  mergeWhenGreen?: boolean;
}

export interface IssueRow {
  number: number;
  title: string;
  open: boolean;
  author: string;
  at: Time;
  url: string;
  comments: number;
  labels?: string[];
  /** Round 17: the labels with their colours. */
  tags?: GhLabel[];
}
export interface IssuePage extends IssueRow {
  repo: string;
  body?: string;
  createdAt: Time;
  events: PrEvent[];
}
export interface RepoPage {
  repo: string;
  url: string;
  description?: string;
  private: boolean;
  defaultBranch?: string;
  stars: number;
  forks: number;
  openIssues: number;
  openPrs: number;
  language?: string;
  pushedAt?: Time;
  readme?: string;
}

/** Round 17 (github): a picture on GitHub's own hosts, fetched by the engine. */
export interface GhImageReply {
  mime: string;
  data: string;
}
export interface GhPeekRef {
  repo: string;
  number?: number;
}
export interface GhPeek {
  repo: string;
  number?: number;
  kind: 'pr' | 'issue' | 'repo' | 'none';
  state?: PrStateG;
  title?: string;
}

export type GhSignInState = 'starting' | 'waiting' | 'signed-in' | 'failed' | 'timed-out' | 'cancelled';
/** Round 15: how it ended, where the engine can tell: GitHub told no, the code ran out, GitHub out of reach. */
export type GhSignInWhy = 'denied' | 'expired' | 'network';
export interface GhSignIn {
  id: Id;
  state: GhSignInState;
  code?: string;
  url?: string;
  words?: string;
  why?: GhSignInWhy | 'unknown';
}
/** Round 15: whose sign-in Lumen uses on that computer: its own (Lumen's GitHub app), or gh's own there. */
export type GhVia = 'lumen' | 'gh';
export interface GhStatus {
  gh: 'ready' | 'missing' | 'signed-out';
  login?: string;
  signIn?: GhSignIn;
  via?: GhVia | 'unknown';
}
export interface GithubEvent {
  machineId: Id;
  status: GhStatus;
}

type Empty = Record<string, never>;
type M = { machineId?: Id };
/** The methods, merged into types.ts's Methods. */
export interface GithubMethods {
  'git.branchList': { params: GitPlace & { currentOnly?: boolean }; reply: BranchListReply };
  'git.switch': { params: GitSwitchParams; reply: Empty };
  'git.stashes': { params: GitPlace; reply: { stashes: Stash[] } };
  'git.stash': { params: GitStashParams; reply: { stashes: Stash[] } };
  'git.history': { params: GitHistoryParams; reply: { commits: GraphCommit[]; more: boolean } };
  'git.show': { params: GitPlace & { id: string }; reply: { commit: CommitPage } };
  'git.showFile': { params: GitPlace & { id: string; path: string }; reply: FileDiffReply };
  'git.conflicts': { params: GitPlace; reply: ConflictsReply };
  'git.resolve': { params: GitResolveParams; reply: ConflictsReply };
  'git.mergeEnd': { params: GitPlace & { end: 'continue' | 'abort' }; reply: Empty };
  'gh.prs': { params: GitPlace & { state: PrListState; limit: number; after?: string }; reply: { repo: string; next?: string; prs: PrRow[] } };
  'gh.pr': { params: GitPlace & { number: number }; reply: { pr: PrPage } };
  'gh.prFile': { params: GitPlace & { number: number; path: string }; reply: FileDiffReply };
  'gh.prAct': { params: GhPrActParams; reply: Empty };
  'gh.issues': { params: GitPlace & { state: PrListState; limit: number; after?: string }; reply: { repo: string; next?: string; issues: IssueRow[] } };
  'gh.issue': { params: GitPlace & { number: number }; reply: { issue: IssuePage } };
  'gh.issueComment': { params: GitPlace & { number: number; body: string }; reply: Empty };
  'gh.repo': { params: GitPlace; reply: { repo: RepoPage } };
  'gh.image': { params: { url: string }; reply: GhImageReply };
  'gh.peek': { params: { refs: GhPeekRef[] }; reply: { items: GhPeek[] } };
  'gh.status': { params: M; reply: GhStatus };
  'gh.signIn': { params: M; reply: GhStatus };
  'gh.signInCancel': { params: M; reply: GhStatus };
  'gh.signOut': { params: M; reply: GhStatus };
  'pr.watch': { params: PrWatchParams; reply: { watch?: PrWatch } };
}
