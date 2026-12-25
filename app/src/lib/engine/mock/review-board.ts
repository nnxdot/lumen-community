// Round 28 (lane review, Sam's 111): the MockEngine's `review.board` and `review.link`, as the engine does them
// (crates/lumen-engine/src/review_board.rs), with made-up data for the demo's projects: a pull request a Codex thread
// made with failing checks, a found secret, an advisory with its fix, a review asked of her, an issue given to her,
// and the quieter rest. The worst data set has long names and many rows. Loaded the first time one is asked.
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { BoardAlert, BoardIssue, BoardPage, BoardPr, ReviewBoard, ReviewLinkParams } from '../../protocol/types-review';
import type { PrCheck } from '../../protocol/types-github';
import type { MockThread, World } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  now(): number;
  emit(event: 'review.board', data: P.Events['review.board']): void;
  later(fn: () => void, ms: number): void;
}

const M = 60_000;
const H = 60 * M;
const D = 24 * H;

const links = new Map<string, string>();
const key = (repo: string, kind: string, n: number) => `${repo.toLowerCase()}#${kind}#${n}`;

function repoOf(p: P.Project) {
  return p.repo ?? `example/${p.name}`;
}

function board(m: Inside, page?: BoardPage): ReviewBoard {
  const now = m.now();
  const ps = m.w.projects.filter((p) => p.isGit);
  const worst = ps[0]?.name.startsWith('lumen-relay-staging') || ps.some((p) => p.name.startsWith('lumen-relay-staging'));
  const thread = (pid: string | undefined, agent?: string) => [...m.threads.values()].find((t) => t.shell.projectId === pid && (!agent || t.shell.agentId === agent) && !t.shell.archived)?.shell.id;
  const fail = (repo: string, names: string[]): PrCheck[] => names.map((name, i) => ({ name, state: 'failing', workflow: 'CI', url: `https://github.com/${repo}/actions/runs/${7000 + i}` }));
  const prs: BoardPr[] = [];
  const issues: BoardIssue[] = [];
  const alerts: BoardAlert[] = [];
  const pr = (repo: string, projectId: string | undefined, why: BoardPr['why'], n: number, title: string, author: string, ago: number, o: Partial<BoardPr> = {}): BoardPr => ({
    repo, projectId, why, number: n, title, state: 'open', author, head: `branch-${n}`, base: 'main', at: now - ago, url: `https://github.com/${repo}/pull/${n}`,
    checks: 'passing', review: 'required', comments: 0, add: 12, del: 3, ...o,
  });
  const [a, b, c] = ps;
  if (a) {
    const repo = repoOf(a);
    const undo = [...m.threads.values()].find((t) => t.shell.pr?.number === 411)?.shell.id;
    prs.push(pr(repo, a.id, undo ? 'agent' : 'mine', 411, 'Undo copies the whole session', 'sam', 1 * H, { review: 'approved', threadId: undo }));
    prs.push(pr(repo, a.id, 'asked', 402, 'Archive threads after a week of no change', 'redfox', 3 * H));
    prs.push(pr(repo, a.id, 'mine', 405, 'Phone: the composer keeps its draft per thread', 'sam', 2 * D, { state: 'draft', checks: 'pending' }));
    prs.push(pr(repo, a.id, 'other', 398, 'Theme tokens for the meters', 'redfox', 5 * H, { checks: 'pending' }));
    issues.push({ repo, projectId: a.id, number: 414, title: 'The usage bar is faint in the dark theme', open: true, author: 'redfox', at: now - 1 * D, url: `https://github.com/${repo}/issues/414`, comments: 2, labels: ['design'] });
    issues.push({ repo, projectId: a.id, number: 410, title: 'Windows: a path with a space in the review', open: true, author: 'redfox', at: now - 4 * D, url: `https://github.com/${repo}/issues/410`, comments: 1, labels: ['bug'], threadId: thread(a.id, 'claude') });
  }
  if (b) {
    const repo = repoOf(b);
    const codex = thread(b.id, 'codex');
    prs.push(pr(repo, b.id, codex ? 'agent' : 'mine', 409, 'Retry the relay with backoff', 'sam', 2 * H, { checks: 'failing', threadId: codex, failing: fail(repo, ['build (macos-14)', 'lint']) }));
    prs.push(pr(repo, b.id, 'mine', 407, 'Bump httpx to 0.28', 'sam', 9 * H, { review: 'approved' }));
    issues.push({ repo, projectId: b.id, number: 40, title: 'Retry budget per host', open: true, author: 'sam', at: now - 3 * D, url: `https://github.com/${repo}/issues/40`, comments: 0 });
    alerts.push({ repo, projectId: b.id, kind: 'secret', number: 1, title: 'Slack Incoming Webhook URL', level: 'none', url: `https://github.com/${repo}/security/secret-scanning/1`, at: now - 5 * H });
    alerts.push({ repo, projectId: b.id, kind: 'dependabot', number: 7, title: 'path traversal in the dev server', level: 'high', package: 'vite', range: '< 7.0.6', fixedIn: '7.0.6', path: 'Relay/web/package.json', url: `https://github.com/${repo}/security/dependabot/7`, at: now - 1 * D });
  }
  if (c) {
    const repo = repoOf(c);
    alerts.push({ repo, projectId: c.id, kind: 'dependabot', number: 3, title: 'esbuild lets any site read the dev server', level: 'low', package: 'esbuild', range: '<= 0.24.2', url: `https://github.com/${repo}/security/dependabot/3`, at: now - 6 * D, path: 'package.json' });
    prs.push(pr(repo, c.id, 'mine', 26, 'Lazy load the hero image', 'sam', 2 * D, { review: 'approved' }));
    prs.push(pr(repo, c.id, 'other', 25, 'Blog index pagination', 'redfox', 3 * D, { checks: 'pending' }));
  }
  if (worst) {
    const repo = repoOf(ps[0]);
    for (let i = 0; i < 18; i++)
      prs.push(pr(repo, ps[0].id, i % 3 ? 'other' : 'asked', 600 + i, `A pull request with a very long title that names every file it touches across the relay and the staging servers, number ${i}`, `contributor-with-a-long-login-${i}`, (i + 1) * H, { checks: i % 4 ? 'passing' : 'failing' }));
    for (let i = 0; i < 6; i++)
      issues.push({ repo, projectId: ps[0].id, number: 900 + i, title: `Mailbox sealed twice when the eu west staging relay restarts during a long upload, case ${i}`, open: true, author: 'someone', at: now - i * D, url: `https://github.com/${repo}/issues/${900 + i}`, comments: i });
  }
  const health = (p: P.Project, i: number): ReviewBoard['repos'][number] => ({ repo: repoOf(p), projectId: p.id, health: i === 1 ? 'failing' : 'passing', branch: 'main' });
  tie(m, issues, alerts);
  const next: BoardPage[] = [];
  function portion<T extends BoardPr | BoardIssue>(items: T[], prs: boolean) {
    return ps.flatMap((p) => {
      const repo = repoOf(p);
      if (page && (page.repo !== repo || page.prs !== prs)) return [];
      const rows = items.filter((x) => x.projectId === p.id);
      const start = Number(page?.after ?? 0);
      const end = start + (page ? 20 : 8);
      if (rows.length > end) next.push({ repo, prs, after: String(end) });
      return rows.slice(start, end);
    });
  }
  const slice = { prs: portion(prs, true), issues: portion(issues, false), ...(next.length ? { next } : {}) };
  if (page) return { at: now, login: 'sam', repos: [], alerts: [], ...slice };
  return {
    at: now - 1 * M,
    login: 'sam',
    repos: ps.map(health),
    ...slice,
    alerts,
    ...(b ? { gaps: [{ repo: repoOf(b), kind: 'code' as const, why: 'scope' as const }] } : {}),
  };
}

/** The threads started from Review, as they are now (a link taken away or a thread gone lets go of its row). */
function tie(m: Inside, issues: BoardIssue[], alerts: BoardAlert[]) {
  for (const x of issues) {
    const t = links.get(key(x.repo, 'issue', x.number));
    if (t && m.threads.has(t)) x.threadId = t;
    else delete x.threadId;
  }
  for (const x of alerts) {
    const t = links.get(key(x.repo, x.kind, x.number));
    if (t && m.threads.has(t)) x.threadId = t;
    else delete x.threadId;
  }
}

// Round 29 (Sam's 133): as the engine keeps it (crates/lumen-engine/src/review_board.rs): the board read last, given
// at once; asked with `fresh` or two minutes after, read again behind it (`reading`), the new one sent as `review.board`
// a moment later (one pull request has a new comment by then, so a changed row comes in).
const keptBy = new WeakMap<Inside, { b: ReviewBoard; at: number; behind: boolean }>();

export async function handle(m: Inside, method: string, p: Record<string, unknown>): Promise<unknown> {
  const gh = (m.w as World & { github?: { out?: boolean } }).github;
  if (method === 'review.board') {
    if (gh?.out) {
      keptBy.delete(m);
      throw new EngineError('unavailable', 'gh is not signed in');
    }
    if (p.page) return board(m, p.page as BoardPage);
    const k = keptBy.get(m);
    if (!k) {
      const b = board(m);
      keptBy.set(m, { b, at: m.now(), behind: false });
      return b;
    }
    if (!k.behind && (p.fresh || m.now() - k.at > 2 * M)) {
      k.behind = true;
      m.later(() => {
        // GitHub's own times stay as they were: the rows read again are the kept ones, one with a new comment.
        const b: ReviewBoard = JSON.parse(JSON.stringify(k.b));
        const pr = b.prs.find((x) => x.why === 'asked');
        if (pr) pr.comments += 1;
        keptBy.set(m, { b: { ...b, at: m.now() }, at: m.now(), behind: false });
        m.emit('review.board', { board: { ...b, at: m.now() } });
      }, 1500);
    }
    tie(m, k.b.issues, k.b.alerts);
    return k.behind ? { ...k.b, reading: true } : k.b;
  }
  if (method === 'review.link') {
    const q = p as unknown as ReviewLinkParams;
    if (q.threadId && !m.threads.has(q.threadId)) throw new EngineError('not-found', 'no such thread');
    const k = key(q.repo, q.kind === 'issue' ? 'issue' : (q.alert ?? 'dependabot'), q.number);
    if (q.threadId) links.set(k, q.threadId);
    else links.delete(k);
    return {};
  }
  throw new EngineError('not-found', `no method ${method}`);
}
