// Round 28 (lane review, Sam's 111; drawing r28-notes/30b-review.html): the Review page's rows, made from the engine's
// board (`review.board`) and the threads ready to look at. Pure, so the order and the words are tested alone.
//
// Needs you, most urgent first: a pull request an agent of hers made whose checks fail, a found secret, a critical or
// high alert, a pull request she was asked to review, one of hers with failing checks or changes asked for, a thread
// ready to look at, an issue given to her that no thread is on, a medium alert with a fix. The rest of what is open
// folds under "N more": waiting on others or ready to merge.
import type { BoardAlert, BoardIssue, BoardPr, ReviewBoard } from '../../protocol/types-review';
import { WRV } from '../../words-r28-review';

export type Tab = 'needs' | 'prs' | 'issues' | 'security';
export type Tone = 'red' | 'amber' | 'blue' | 'green' | 'tx' | 'quiet';
export type RowKind = 'pr' | 'issue' | 'alert' | 'ready';

/** A thread ready to look at, as the app's lists know it. */
export interface ReadyThread {
  id: string;
  title: string;
  at: number;
  agentId: string;
  project?: string;
}

export interface Row {
  key: string;
  kind: RowKind;
  /** The repository (`owner/name`), absent for a thread ready to look at. */
  repo?: string;
  number?: number;
  title: string;
  /** The status word in colour, then the place (`relay #48`) and when. */
  status: string;
  tone: Tone;
  place: string;
  at: number;
  /** Where it needs her (lower is sooner); absent: it folds under "N more". */
  rank?: number;
  /** Its state icon and its colour as the GitHub pages draw it. */
  icon: string;
  ink: 'open' | 'closed' | 'warn' | 'q' | 'merged';
  /** Whose face shows at its end: an agent's, or a GitHub login's. */
  agentId?: string;
  login?: string;
  threadId?: string;
  /** The agent on it (an issue's or an alert's thread), shown as "<agent> on it". */
  onIt?: string;
  pr?: BoardPr;
  issue?: BoardIssue;
  alert?: BoardAlert;
}

/** `relay #48` from `sam/relay` and 48. */
export const placeOf = (repo: string, n?: number) => `${repo.split('/').pop()}${n !== undefined ? ` #${n}` : ''}`;

const LEVEL: Record<string, number> = { critical: 0, high: 1, medium: 2, low: 3, none: 1 };

function prRow(x: BoardPr, agentOf: (tid: string) => string | undefined): Row {
  const failing = x.checks === 'failing';
  const n = x.failing?.length ?? 0;
  const agentId = x.threadId ? agentOf(x.threadId) : undefined;
  let status: string = WRV.open;
  let tone: Tone = 'quiet';
  let rank: number | undefined;
  if (x.why === 'agent' && failing) {
    status = n ? WRV.failing(n) : WRV.failingNone;
    tone = 'red';
    rank = 0;
  } else if (x.why === 'asked') {
    status = failing ? `${WRV.wantsReview} · ${n ? WRV.failing(n) : WRV.failingNone}` : WRV.wantsReview;
    tone = failing ? 'red' : 'blue';
    rank = 3;
  } else if ((x.why === 'mine' || x.why === 'agent') && x.state !== 'draft' && (failing || x.review === 'changes')) {
    status = failing ? (n ? WRV.failing(n) : WRV.failingNone) : WRV.changesAsked;
    tone = failing ? 'red' : 'amber';
    rank = 4;
  } else if (x.state === 'draft') status = WRV.draft;
  else if (x.checks === 'pending') status = WRV.waitingChecks;
  else if (x.review === 'approved' && x.checks !== 'failing') status = WRV.readyToMerge;
  else if (failing) status = n ? WRV.failing(n) : WRV.failingNone;
  else status = WRV.waitingReview;
  return {
    key: `pr:${x.repo}#${x.number}`,
    kind: 'pr',
    repo: x.repo,
    number: x.number,
    title: x.title,
    status,
    tone,
    place: placeOf(x.repo, x.number),
    at: x.at,
    rank,
    icon: 'git-pull-request',
    ink: rank === undefined ? 'q' : x.state === 'draft' ? 'q' : 'open',
    ...(agentId ? { agentId } : { login: x.author }),
    threadId: x.threadId,
    pr: x,
  };
}

function issueRow(x: BoardIssue, agentOf: (tid: string) => string | undefined, agentName: (id: string) => string): Row {
  const on = x.threadId ? agentOf(x.threadId) : undefined;
  return {
    key: `issue:${x.repo}#${x.number}`,
    kind: 'issue',
    repo: x.repo,
    number: x.number,
    title: x.title,
    status: on ? WRV.onIt(agentName(on)) : WRV.assigned,
    tone: on ? 'tx' : 'tx',
    place: placeOf(x.repo, x.number),
    at: x.at,
    rank: on ? undefined : 6,
    icon: 'circle-dot',
    ink: on ? 'q' : 'open',
    ...(on ? { agentId: on, onIt: on } : { login: x.author }),
    threadId: x.threadId,
    issue: x,
  };
}

function alertRow(x: BoardAlert, agentOf: (tid: string) => string | undefined, agentName: (id: string) => string): Row {
  const on = x.threadId ? agentOf(x.threadId) : undefined;
  const lv = WRV.level[x.level] ?? WRV.level.none;
  let status: string;
  let tone: Tone;
  let rank: number | undefined;
  if (x.kind === 'secret') {
    status = WRV.secretFound;
    tone = 'red';
    rank = 1;
  } else {
    const fix = x.kind === 'dependabot' ? (x.fixedIn ? WRV.fixedIn(x.fixedIn) : WRV.noFix) : WRV.codeScanning;
    status = `${lv} · ${fix}`;
    tone = x.level === 'critical' ? 'red' : x.level === 'high' ? 'amber' : 'quiet';
    rank = x.level === 'critical' || x.level === 'high' ? 2 : x.level === 'medium' && (x.kind !== 'dependabot' || x.fixedIn) ? 7 : undefined;
  }
  if (on) {
    status = WRV.onIt(agentName(on));
    tone = 'tx';
    rank = undefined;
  }
  return {
    key: `alert:${x.repo}#${x.kind}#${x.number}`,
    kind: 'alert',
    repo: x.repo,
    number: x.number,
    title: x.kind === 'dependabot' && x.package && !x.title.toLowerCase().startsWith(x.package.toLowerCase()) ? `${x.package}: ${x.title}` : x.title,
    status,
    tone,
    place: placeOf(x.repo),
    at: x.at,
    rank,
    icon: x.kind === 'secret' ? 'key-round' : 'shield-alert',
    ink: rank === undefined ? 'q' : x.kind === 'secret' || x.level === 'critical' ? 'closed' : 'warn',
    ...(on ? { agentId: on, onIt: on } : {}),
    threadId: x.threadId,
    alert: x,
  };
}

function readyRow(t: ReadyThread): Row {
  return {
    key: `ready:${t.id}`,
    kind: 'ready',
    title: t.title,
    status: WRV.readyToLook,
    tone: 'green',
    place: t.project ?? '',
    at: t.at,
    rank: 5,
    icon: 'git-pull-request',
    ink: 'open',
    agentId: t.agentId,
    threadId: t.id,
  };
}

export interface Lists {
  needs: Row[];
  quiet: Row[];
  prs: Row[];
  issues: Row[];
  security: Row[];
}

const byNeed = (a: Row, b: Row) => (a.rank ?? 99) - (b.rank ?? 99) || b.at - a.at;

/** Every list of the page, for the repository chosen (`null`: all of them). */
export function lists(
  b: ReviewBoard | null,
  ready: ReadyThread[],
  repo: string | null,
  agentOf: (tid: string) => string | undefined,
  agentName: (id: string) => string,
  projectRepo: (projectName: string) => string | undefined = () => undefined,
): Lists {
  const mine = (r: string | undefined) => !repo || (r ?? '').toLowerCase() === repo.toLowerCase();
  const prs = (b?.prs ?? []).filter((x) => mine(x.repo)).map((x) => prRow(x, agentOf));
  const issues = (b?.issues ?? []).filter((x) => mine(x.repo)).map((x) => issueRow(x, agentOf, agentName));
  const alerts = (b?.alerts ?? [])
    .filter((x) => mine(x.repo))
    .map((x) => alertRow(x, agentOf, agentName))
    .sort((a, c) => (LEVEL[a.alert!.level] ?? 4) - (LEVEL[c.alert!.level] ?? 4) || c.at - a.at);
  // A thread ready to look at shows under its project's repository, and under all of them.
  const readyRows = ready.filter((t) => !repo || (t.project && projectRepo(t.project)?.toLowerCase() === repo.toLowerCase())).map(readyRow);
  const all = [...prs, ...issues, ...alerts, ...readyRows];
  return {
    needs: all.filter((r) => r.rank !== undefined).sort(byNeed),
    quiet: all.filter((r) => r.rank === undefined).sort((a, c) => c.at - a.at),
    prs: [...prs].sort(byNeed),
    issues: [...issues].sort(byNeed),
    security: alerts,
  };
}

/** How many things need her in each repository (the sidebar's counts), by `owner/name` in lower case. */
export function needCounts(b: ReviewBoard | null, agentOf: (tid: string) => string | undefined, agentName: (id: string) => string): Map<string, number> {
  const m = new Map<string, number>();
  for (const r of lists(b, [], null, agentOf, agentName).needs) if (r.repo) m.set(r.repo.toLowerCase(), (m.get(r.repo.toLowerCase()) ?? 0) + 1);
  return m;
}

/** The words an agent gets for a row. */
export function fixMessage(r: Row): string {
  if (r.pr) return WRV.fixChecks(r.pr.number, r.pr.repo, (r.pr.failing ?? []).map((c) => c.name));
  if (r.issue) return WRV.fixIssue(r.issue.number, r.issue.title, r.issue.url);
  const a = r.alert;
  if (!a) return '';
  if (a.kind === 'secret') return WRV.fixSecret(a.title, a.repo, a.url);
  if (a.kind === 'code') return WRV.fixCode(a.title, a.path, a.url);
  return WRV.fixAdvisory(a.package ?? a.title, a.fixedIn, a.path, a.title, a.url);
}
