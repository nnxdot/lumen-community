// Branches, stashes, history, conflicts and GitHub in the MockEngine (docs/GITHUB.md), as the engine does them, with
// a world of made-up data: a history with merges, branches ahead and behind, two stashes, pull requests with checks,
// reviews and comments, issues, the repository's page, a merge stopped on two files in the relay, and GitHub's device
// sign-in. Loaded the first time one of these methods is called; nothing here touches a network or a disk.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type * as G from '../../protocol/types-github';
import type { MockThread, World } from './world';
import { ghStatus } from './gh-status';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  opts: { still: boolean; speed: number };
  runs: Map<string, unknown>;
  now(): number;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  later(fn: () => void, ms: number): unknown;
  thread(id: string): MockThread;
  touch(t: MockThread, work?: boolean): void;
  notice(t: MockThread, n: P.NoticeKind, extra?: Partial<P.NoticeEntry>): void;
  send(t: MockThread, text: string): { queued: boolean };
}

const H = 3_600_000;
const D = 24 * H;

interface Repo {
  project: P.Project;
  branches: G.BranchInfo[];
  history: G.GraphCommit[];
  stashes: G.Stash[];
  prs: G.PrPage[];
  issues: G.IssuePage[];
  page: G.RepoPage;
  conflicts: G.ConflictsReply;
}
interface GhWorld {
  repos: Map<string, Repo>;
  signIn?: G.GhSignIn;
  signedIn: boolean;
  /** Signed out by gh.signOut (the computer's gh as a whole; a project's own gh state is round 2's demo). */
  out?: boolean;
}

const FILES = ['src/usage/UsageMeter.kt', 'src/usage/LimitWindow.kt', 'Server/lumen-server.py', 'Relay/lumen_relay.py', 'app/src/lib/screens/ReviewPane.svelte', 'crates/lumen-engine/src/gitops.rs', 'docs/GITHUB.md', 'README.md'];
const SUBJECTS = [
  'Monthly limits in the meter',
  'The relay keeps its mailbox across restarts',
  'Fix the Fold seam on the right page',
  'Translations for the usage page',
  'A checkpoint is restored only where it was taken',
  'Quiet the idle timer',
  'Name the agent in its reply',
  'Read Codex limits from its own file',
  'The composer keeps its draft per thread',
  'Undo keeps the turn it undid',
  'One word for each computer\'s reach',
  'Steer a working agent',
  'Archive threads after a week',
  'Pick the default model per agent',
];

function hash(s: string) {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0;
  return h;
}
const hex = (seed: string) => {
  let out = '';
  let h = hash(seed);
  while (out.length < 40) {
    h = Math.imul(h ^ (h >>> 13), 2246822507) >>> 0;
    out += h.toString(16).padStart(8, '0');
  }
  return out.slice(0, 40);
};

/** A history of 40-odd commits with merges, the current branch two ahead of main, and an open lane off an older main. */
function makeHistory(p: P.Project, now: number, current: string): G.GraphCommit[] {
  const made: G.GraphCommit[] = [];
  let t = now - 40 * D;
  const make = (subject: string, parents: string[], author = 'Sam', refs?: string[]) => {
    t += 7 * H;
    const id = hex(`${p.id}:${made.length}:${subject}`);
    made.push({ id, short: id.slice(0, 7), subject, at: t, author, parents, ...(refs ? { refs } : {}) });
    return id;
  };
  let head = make('First commit', []);
  let fork = head;
  for (let i = 1; i < 30; i++) {
    if (i % 7 === 0) {
      const name = ['usage-card', 'relay-retry', 'fold-seam', 'turn-chapters'][(i / 7 - 1) % 4];
      const s1 = make(`${SUBJECTS[i % SUBJECTS.length]} (start)`, [head], 'Codex');
      const s2 = make(`${SUBJECTS[(i + 3) % SUBJECTS.length]}`, [s1], 'Codex');
      const m2 = make(SUBJECTS[(i + 5) % SUBJECTS.length], [head]);
      head = make(`Merge branch '${name}'`, [m2, s2]);
    } else head = make(SUBJECTS[i % SUBJECTS.length], [head], i % 3 ? 'Sam' : 'Claude Code');
    if (i === 24) fork = head;
    if (i === 20) made[made.length - 1].refs = ['tag: v1.0.8'];
  }
  made[made.length - 1].refs = [...(made[made.length - 1].refs ?? []), 'origin/main', 'main'];
  const r1 = make('Lumen Next: a Tauri shell', [fork], 'Claude Code');
  const r2 = make('The engine in Rust', [r1], 'Claude Code');
  make('The review you can find your way round', [r2], 'Claude Code', ['origin/remake/tauri-rust', 'remake/tauri-rust']);
  const a1 = make('Usage bars match the drawing', [head]);
  make('Plan limits read from the agents\' sites', [a1], 'Sam', [`HEAD -> ${current}`, `origin/${current}`]);
  return made.sort((a, b) => b.at - a.at);
}

function diffLines(seed: string, add: number, del: number): P.DiffLine[] {
  const out: P.DiffLine[] = [];
  let o = 10 + (hash(seed) % 40);
  let n = o;
  const code = (i: number) => ['val left = window.limit - window.used', 'if (left < 0.2) return Tone.Low', 'return Tone.Ok', 'fun label(w: Window) = w.name.uppercase()', '// what a bar shows', 'const RESET = "resets in"', 'let mut tries = 0;', 'tries += 1;'][(hash(seed) + i) % 8];
  out.push({ kind: 'hunk', text: `@@ -${o},${del + 3} +${n},${add + 3} @@ fun meter()` });
  for (let i = 0; i < 2; i++) out.push({ kind: 'context', old: o++, new: n++, text: code(i) });
  for (let i = 0; i < Math.min(del, 40); i++) out.push({ kind: 'del', old: o++, text: code(i + 2) });
  for (let i = 0; i < Math.min(add, 60); i++) out.push({ kind: 'add', new: n++, text: code(i + 5) });
  out.push({ kind: 'context', old: o++, new: n++, text: '}' });
  return out;
}

function makeRepo(m: Inside, p: P.Project, index: number): Repo {
  const now = m.now();
  const name = `example/${p.name}`;
  const current = p.branch ?? 'main';
  const worktrees = [...m.threads.values()].filter((t) => t.shell.projectId === p.id && t.shell.worktree);
  const history = makeHistory(p, now, current);
  const branches: G.BranchInfo[] = [
    { name: current, current: true, remote: false, at: now - 2 * H, subject: history[0].subject, upstream: `origin/${current}`, against: `origin/${current}`, ahead: index === 0 ? 2 : 0, behind: index === 0 ? 1 : 0 },
    ...(current !== 'main' ? [{ name: 'main', current: false, remote: false, at: now - 30 * H, subject: 'Merge branch \'turn-chapters\'', upstream: 'origin/main', against: 'origin/main', ahead: 0, behind: 3 }] : []),
    { name: 'remake/tauri-rust', current: false, remote: false, at: now - 5 * H, subject: 'The review you can find your way round', upstream: 'origin/remake/tauri-rust', against: 'origin/remake/tauri-rust', ahead: 0, behind: 0 },
    ...worktrees.map((t, i) => ({ name: t.shell.worktree!.branch, current: false, remote: false, at: now - (i + 1) * H, subject: t.shell.title, against: 'main', ahead: t.shell.ahead ?? 1, behind: 2, threadId: t.shell.id })),
    { name: 'fix/relay-backoff', current: false, remote: false, at: now - 4 * D, subject: 'Back off for longer after the third try', against: 'main', ahead: 3, behind: 41 },
    { name: 'old-usage-card', current: false, remote: false, at: now - 30 * D, subject: 'The usage card, first try', upstream: 'origin/old-usage-card', gone: true, ahead: 0, behind: 0 },
    { name: `origin/${current}`, current: false, remote: true, at: now - 3 * H, subject: history[1].subject, ahead: 0, behind: 0 },
    { name: 'origin/main', current: false, remote: true, at: now - 30 * H, subject: 'Merge branch \'turn-chapters\'', ahead: 0, behind: 0 },
    { name: 'origin/remake/tauri-rust', current: false, remote: true, at: now - 5 * H, subject: 'The review you can find your way round', ahead: 0, behind: 0 },
    { name: 'origin/redfox/windows-paths', current: false, remote: true, at: now - 2 * D, subject: 'Paths with a backslash in the review', ahead: 0, behind: 0 },
  ];
  const stashes: G.Stash[] =
    index === 0 || index === 2
      ? [
          { id: hex(`${p.id}:stash:0`), index: 0, message: 'Half of the usage card\'s new colours', at: now - 3 * H, branch: current, files: ['src/usage/UsageMeter.kt', 'src/usage/LimitWindow.kt'] },
          { id: hex(`${p.id}:stash:1`), index: 1, message: 'WIP on main: a1b2c3d Try the relay on port 443', at: now - 6 * D, branch: 'main', files: ['Relay/lumen_relay.py'] },
        ]
      : [];
  const pr = (n: number, title: string, state: G.PrStateG, checks: G.PrChecksG, review: G.PrReview, author: string, head: string, ago: number, extra: Partial<G.PrPage> = {}): G.PrPage => {
    const files = FILES.slice(n % 3, (n % 3) + 2 + (n % 4)).map((path, i) => ({ path, add: 4 + ((n + i) * 7) % 60, del: ((n + i) * 3) % 14 }));
    const add = files.reduce((a, f) => a + f.add, 0);
    const del = files.reduce((a, f) => a + f.del, 0);
    const thread = [...m.threads.values()].find((t) => t.shell.projectId === p.id && t.shell.pr?.number === n);
    return {
      number: n, title, state, author, head, base: 'main', at: now - ago, url: `https://github.com/${name}/pull/${n}`, checks, review, comments: extra.events?.filter((e) => e.kind === 'comment').length ?? 0, add, del,
      ...(thread ? { threadId: thread.shell.id } : {}),
      repo: name, body: '', createdAt: now - ago - 2 * D, mergeable: 'yes', checkRuns: [], files, events: [], ...extra,
    };
  };
  const checksFor = (s: G.PrChecksG): G.PrCheck[] => [
    { name: 'build (macos-14)', state: s === 'failing' ? 'failing' : s === 'pending' ? 'pending' : 'passing', workflow: 'CI', url: `https://github.com/${name}/actions/runs/1` },
    { name: 'build (windows-2022)', state: s === 'pending' ? 'pending' : 'passing', workflow: 'CI', url: `https://github.com/${name}/actions/runs/2` },
    { name: 'engine tests', state: s === 'none' ? 'skipped' : 'passing', workflow: 'CI' },
    { name: 'lint', state: 'passing', workflow: 'CI' },
  ];
  const thread411 = [...m.threads.values()].find((t) => t.shell.pr?.number === 411);
  const prs: G.PrPage[] =
    index === 2
      ? []
      : [
          pr(411, thread411?.shell.title ?? 'Undo copies the whole session', 'open', 'passing', 'approved', 'sam', thread411?.shell.worktree?.branch ?? 'lumen/undo-session', 1 * H, {
            body: 'Edit and Resend now starts from the edited turn: the session is forked at that message, not copied whole.\n\n- the turn edited away is gone from the agent too\n- tests in `test_undo.py`',
            checkRuns: checksFor('passing'),
            events: [
              { kind: 'commit', at: now - 30 * H, author: 'Claude Code', body: 'Fork the session at the edited message', short: 'a41c9e0' },
              { kind: 'comment', at: now - 20 * H, author: 'redfox', body: 'Does this keep the checkpoint of the turn before?' },
              { kind: 'comment', at: now - 19 * H, author: 'sam', body: 'Yes, the checkpoint stays with the message it was taken before.' },
              { kind: 'review', at: now - 2 * H, author: 'redfox', review: 'approved', body: 'Tried it on Windows too. Looks right.' },
            ],
          }),
          pr(409, 'Read Codex limits from its own file', 'open', 'failing', 'changes', 'redfox', 'redfox/codex-limits', 5 * H, {
            body: 'Codex writes its limits to `~/.codex/limits.json`; read them from there instead of asking its server.',
            checkRuns: checksFor('failing'),
            mergeable: 'conflicts',
            events: [
              { kind: 'commit', at: now - 50 * H, author: 'redfox', body: 'Read the limits file', short: '77ab012' },
              { kind: 'review', at: now - 6 * H, author: 'sam', review: 'changes', body: 'The file can be missing on a fresh install: the meter should say it does not know yet, not 0%.' },
              { kind: 'commit', at: now - 5 * H, author: 'redfox', body: 'Say when the limits are not known', short: '9c0de11' },
            ],
            lineComments: [{ path: FILES[1], line: 14, author: 'sam', at: now - 6 * H, body: 'This reads 0 when the file is missing.' }],
          }),
          pr(405, 'Phone: the composer keeps its draft per thread', 'draft', 'pending', 'required', 'sam', 'phone-drafts', 2 * D, { checkRuns: checksFor('pending') }),
          pr(402, 'Archive threads after a week of no change', 'open', 'none', 'required', 'claude-code[bot]', 'lumen/archive-after-a-week', 3 * D),
          pr(398, 'Fix the Fold seam on the right page', 'merged', 'passing', 'approved', 'sam', 'fold-seam', 6 * D, { checkRuns: checksFor('passing') }),
          pr(391, 'Try the relay on port 443', 'closed', 'failing', 'none', 'sam', 'relay-443', 12 * D),
        ];
  for (const x of prs) x.comments = x.events.filter((e) => e.kind === 'comment').length + (x.lineComments?.length ?? 0);
  const issue = (n: number, title: string, open: boolean, author: string, ago: number, labels: string[], body: string, events: G.PrEvent[] = []): G.IssuePage => ({
    number: n, title, open, author, at: now - ago, url: `https://github.com/${name}/issues/${n}`, comments: events.length, labels, repo: name, body, createdAt: now - ago - D, events,
  });
  const issues: G.IssuePage[] =
    index === 2
      ? []
      : [
          issue(417, 'Browsing folders on a server says to go to This PC', true, 'redfox', 3 * H, ['bug', 'server'], 'My PC asked my server to browse folders and was told to go to Settings → This PC, which is the wrong computer.', [
            { kind: 'comment', at: now - 2 * H, author: 'sam', body: 'The words are the app\'s on the same machine only. Fixing it in Server 32.' },
          ]),
          issue(414, 'The usage bar is faint in the dark theme', true, 'sam', 2 * D, ['design'], 'At Vivid the bar is hard to see.'),
          issue(410, 'Windows: a path with a space in the review', true, 'redfox', 4 * D, ['bug', 'windows'], 'A file under `Program Files` shows twice.'),
          issue(388, 'Sign in to GitHub from the phone', false, 'sam', 20 * D, ['feature'], 'So a server can clone private repositories.'),
        ];
  const page: G.RepoPage = {
    repo: name,
    url: `https://github.com/${name}`,
    description: index === 0 ? 'Run coding agents side by side on a Mac or PC, and steer them from a phone.' : 'The Lumen Relay: end-to-end encrypted mailboxes between devices.',
    private: true,
    defaultBranch: 'main',
    stars: index === 0 ? 128 : 9,
    forks: index === 0 ? 7 : 1,
    openIssues: issues.filter((i) => i.open).length,
    openPrs: prs.filter((x) => x.state === 'open' || x.state === 'draft').length,
    language: index === 0 ? 'Kotlin' : 'Python',
    pushedAt: now - 2 * H,
    readme: `# ${p.name}\n\n${index === 0 ? 'Lumen runs coding agents (Claude Code, Codex and others) on your computers and lets you steer them from anywhere.' : 'The relay carries sealed messages between your devices.'}\n\n## Building\n\n\`\`\`sh\n./gradlew :shared:desktopTest\n\`\`\`\n\nSee \`docs/\` for the protocol.\n`,
  };
  // The relay has a merge stopped on two files.
  const conflicts: G.ConflictsReply =
    index === 1
      ? {
          op: 'merge',
          theirs: 'main',
          ours: current,
          files: [
            {
              path: 'Relay/lumen_relay.py',
              seen: 'seen-1',
              conflicts: 2,
              parts: [
                { same: ['async def deliver(box, sealed):', '    tries = 0'] },
                { ours: ['    while tries < 5:', '        wait = min(60, 2 ** tries)'], theirs: ['    while tries < 3:', '        wait = 1 + tries'], base: ['    while tries < 3:', '        wait = 1'] },
                { same: ['        if await box.put(sealed):', '            return True', '        tries += 1'] },
                { ours: ['        await asyncio.sleep(wait + random.random())'], theirs: ['        await asyncio.sleep(wait)'] },
                { same: ['    return False'] },
              ],
            },
            {
              path: 'Relay/test_lumen_relay.py',
              seen: 'seen-2',
              conflicts: 1,
              parts: [
                { same: ['def test_a_retry_waits_longer_each_time(self):'] },
                { ours: ['    self.assertEqual(waits(5), [1, 2, 4, 8, 16])'], theirs: ['    self.assertEqual(waits(3), [1, 2, 3])'] },
              ],
            },
            { path: 'Relay/static/logo.png', seen: 'seen-3', conflicts: 0, parts: [], why: 'binary' },
          ],
        }
      : { files: [] };
  // The worst data: long names everywhere, a hundred branches, many pull requests and issues.
  if (m.w.projects[0]?.name.startsWith('lumen-relay-staging') || m.w.threads.length > 200) {
    branches.splice(1, 0, ...Array.from({ length: 100 }, (_, i) => ({ name: `feature/a-branch-whose-name-goes-on-and-on-to-show-how-it-is-cut-${i + 1}`, current: false, remote: false, at: now - (i + 2) * H, subject: 'A commit subject that is long enough to run past the end of the row on every screen there is', against: 'main', ahead: 1200 + i, behind: 34_000 + i })));
    prs.push(...Array.from({ length: 40 }, (_, i) => pr(300 - i, `A pull request whose title is long enough to wrap twice on a phone and run past the row on a computer ${i + 1}`, i % 4 === 0 ? 'draft' : 'open', (['failing', 'pending', 'passing', 'none'] as const)[i % 4], (['changes', 'required', 'approved', 'none'] as const)[i % 4], 'someone-with-a-very-long-github-login', `feature/a-branch-whose-name-goes-on-and-on-${i}`, (i + 4) * D)));
    issues.push(...Array.from({ length: 30 }, (_, i) => issue(200 - i, `An issue whose title says everything at once and then some more so that it is cut ${i + 1}`, i % 3 !== 0, 'someone-with-a-very-long-github-login', (i + 5) * D, ['bug', 'needs-design', 'windows', 'a-label-that-is-long'], 'What it says, at some length, so that the page has a body to show and wrap across several lines on a phone.')));
    stashes.push(...Array.from({ length: 12 }, (_, i) => ({ id: hex(`${p.id}:stash:w${i}`), index: stashes.length + i, message: `WIP on feature/a-branch-whose-name-goes-on-and-on: a1b2c3d A stash message that is long enough to be cut ${i}`, at: now - (i + 9) * D, branch: 'feature/a-branch-whose-name-goes-on-and-on', files: FILES })));
  }
  return { project: p, branches, history, stashes, prs, issues, page, conflicts };
}

function gh(m: Inside): GhWorld {
  const w = m.w as World & { github?: GhWorld };
  return (w.github ??= { repos: new Map(), signedIn: false });
}
function work(m: Inside) {
  return (m.w as World & { work?: { git: Map<string, P.GitState> } }).work;
}
function repoAt(m: Inside, p: G.GitPlace) {
  if (p.repo) return foreignAt(m, p.repo);
  let pid = p.projectId;
  if (p.threadId) pid = m.thread(p.threadId).shell.projectId;
  const project = m.w.projects.find((x) => x.id === pid);
  if (!project) throw new EngineError(p.threadId ? 'conflict' : 'not-found', p.threadId ? 'the thread has no project' : 'no such project');
  if (!project.isGit) throw new EngineError('conflict', 'fatal: not a git repository');
  const g = gh(m);
  let r = g.repos.get(project.id);
  if (!r) {
    r = makeRepo(m, project, m.w.projects.indexOf(project));
    g.repos.set(project.id, r);
  }
  return r;
}
/** Round 16 (ghlinks): any repository by its name, as a GitHub link opened in Lumen names it: a made-up one of the
 *  same shape for every name (an issue #1 with a comment, a pull request #2, a closed issue #3), and a name with
 *  "private" in it GitHub doesn't show to this account, in gh's words. Nothing here is any real repository's. */
function foreignAt(m: Inside, name: string): Repo {
  if (!/^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})\/[A-Za-z0-9._][A-Za-z0-9._-]{0,99}$/.test(name) || name.endsWith('.git')) throw new EngineError('bad-request', `not a GitHub repository: ${name}`);
  if (gh(m).out) throw new EngineError('unavailable', 'gh is not signed in');
  if (/private/i.test(name)) throw new EngineError('conflict', `GraphQL: Could not resolve to a Repository with the name '${name}'. (repository)`);
  const g = gh(m);
  const key = `gh:${name.toLowerCase()}`;
  const kept = g.repos.get(key);
  if (kept) return kept;
  const now = m.now();
  const [owner, repo] = name.split('/');
  const project = { id: key, name: repo, path: '', isGit: true, machineId: m.w.machineId } as unknown as P.Project;
  const files = [{ path: 'src/index.ts', add: 18, del: 4 }, { path: 'README.md', add: 3, del: 0 }];
  const prs: G.PrPage[] = [
    {
      number: 2, title: 'Read the settings file once at start', state: 'open', author: 'a-contributor', head: 'settings-once', base: 'main', at: now - 5 * H,
      url: `https://github.com/${name}/pull/2`, checks: 'passing', review: 'required', comments: 1, add: 21, del: 4,
      repo: name, body: `The settings were read on every call. Now once, at start (#1).

- a test in \`src/index.test.ts\`
- see ${owner}/${repo}#3 for the closed one`,
      createdAt: now - 2 * D, mergeable: 'yes', files,
      checkRuns: [{ name: 'test', state: 'passing', workflow: 'CI', url: `https://github.com/${name}/actions/runs/1` }, { name: 'lint', state: 'passing', workflow: 'CI' }],
      events: [
        { kind: 'commit', at: now - 2 * D, author: 'a-contributor', body: 'Read the settings once', short: 'b3c4d5e' },
        { kind: 'comment', at: now - 30 * H, author: 'a-maintainer', body: 'Thanks. Does this keep a change made while it runs?' },
      ],
    },
  ];
  const issue = (n: number, title: string, open: boolean, body: string, events: G.PrEvent[], labels: string[], ago: number): G.IssuePage => ({
    number: n, title, open, author: n === 1 ? 'a-maintainer' : 'someone', at: now - ago, url: `https://github.com/${name}/issues/${n}`, comments: events.length, labels, repo: name, body, createdAt: now - ago - D, events,
  });
  prs[0].tags = [{ name: 'enhancement', color: 'a2eeef' }];
  // Round 17 (github): a merged one with a conversation, as her picture 06's (every name's, made up).
  prs.push({
    number: 13968, title: 'React Hooks', state: 'merged', author: 'a-maintainer', head: 'hooks', base: 'main', at: now - 40 * D,
    url: `https://github.com/${name}/pull/13968`, checks: 'passing', review: 'approved', comments: 2, add: 4210, del: 312,
    repo: name, body: 'Adds the hooks.\n\n<img src="https://github.com/user-attachments/assets/0f1e2d3c-demo" alt="The hooks drawn" width="300">', createdAt: now - 60 * D, mergeable: 'yes', files,
    checkRuns: [{ name: 'test', state: 'passing', workflow: 'CI' }], tags: [{ name: 'CLA Signed', color: 'e7e7e7' }, { name: 'React Core Team', color: '9149d1' }],
    events: [
      { kind: 'comment', at: now - 50 * D, author: 'someone', body: 'A++, merge away when you\'re ready' },
      { kind: 'review', at: now - 45 * D, author: 'a-contributor', review: 'approved', body: 'Looks right.' },
    ],
  });
  const issues: G.IssuePage[] = [
    issue(1, 'The first issue: what this project is for', true, 'A made-up first issue, for the demo: what the project should do first, and what it should leave to others.', [{ kind: 'comment', at: now - 3 * D, author: 'someone', body: 'Agreed. The pull request #2 starts on it.' }], ['discussion'], 4 * D),
    issue(3, 'Settings are read on every call', false, 'Closed by #2.', [], ['bug'], 9 * D),
  ];
  issues[0].tags = [{ name: 'discussion', color: 'c5def5' }, { name: 'good first issue', color: '7057ff' }];
  issues[1].tags = [{ name: 'bug', color: 'd73a4a' }];
  const page: G.RepoPage = {
    repo: name, url: `https://github.com/${name}`, description: 'A made-up repository the demo shows for any name a link gives.', private: false, defaultBranch: 'main',
    stars: 42, forks: 3, openIssues: 1, openPrs: 1, language: 'TypeScript', pushedAt: now - 5 * H,
    readme: readmeOf(owner, repo),
  };
  const r: Repo = { project, branches: [], history: [], stashes: [], prs, issues, page, conflicts: { files: [] } };
  g.repos.set(key, r);
  return r;
}

/** Round 17 (github): a README in the shape real ones have (her picture 07): a heading underlined, badges that link
 *  somewhere, links into the repository and to its own headings, a picture it holds, HTML, a table and code. */
function readmeOf(owner: string, repo: string): string {
  return `${repo} (rg)
------------
${repo} is a made-up line-oriented search tool for the demo. By default it respects gitignore rules.

[![Build status](https://github.com/${owner}/${repo}/workflows/ci/badge.svg)](https://github.com/${owner}/${repo}/actions)
[![Crates.io](https://img.shields.io/crates/v/${repo}.svg)](https://crates.io/crates/${repo})

Dual-licensed under MIT or the [UNLICENSE](https://unlicense.org).

<p align="center"><img src="https://raw.githubusercontent.com/${owner}/${repo}/main/logo.png" alt="The logo" width="120"></p>

### CHANGELOG

Please see the [CHANGELOG](CHANGELOG.md) for a release history.

### Documentation quick links

* [Installation](#installation)
* [User Guide](GUIDE.md)
* [Configuration files](GUIDE.md#configuration-file)

### Screenshot of search results

![A screenshot of a sample search](https://raw.githubusercontent.com/${owner}/${repo}/main/doc/screenshot.png)

### Installation

| Tool | Command | Speed |
| --- | :---: | ---: |
| ${repo} | \`rg foo\` | 0.08 s |
| grep | \`grep -r foo\` | 0.67 s |

\`\`\`sh
$ cargo install ${repo}
\`\`\`

<!-- a comment GitHub doesn't show -->
<details><summary>Building</summary>

Run <code>cargo build --release</code>.<br>
</details>
`;
}

/** Round 17 (github): a made-up picture for an address on GitHub's picture hosts: an avatar is a square of the
 *  login's own colour with its letter; any other is a small landscape. SVG, as the engine hands any picture over. */
function imageOf(url: string): G.GhImageReply {
  const u = new URL(url);
  const login = u.hostname === 'avatars.githubusercontent.com' ? u.pathname.slice(1) : u.hostname === 'github.com' && u.pathname.endsWith('.png') ? u.pathname.slice(1, -4) : '';
  let h = 0;
  for (const c of login || url) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  const hue = h % 360;
  const svg = login
    ? `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="hsl(${hue} 55% 52%)"/><text x="20" y="27" font-family="sans-serif" font-size="20" font-weight="700" fill="#fff" text-anchor="middle">${login[0]?.toUpperCase() ?? '?'}</text></svg>`
    : `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 120"><rect width="320" height="120" fill="hsl(${hue} 40% 86%)"/><path d="M0 120 90 50 150 96 220 30 320 120z" fill="hsl(${hue} 40% 58%)"/><circle cx="268" cy="30" r="14" fill="hsl(${(hue + 40) % 360} 70% 64%)"/></svg>`;
  return { mime: 'image/svg+xml', data: btoa(svg) };
}

const PIC_HOSTS = /^https:\/\/(avatars|raw|user-images|private-user-images|camo|objects|media)\.githubusercontent\.com\/|^https:\/\/github\.com\/([^/]+\.png$|user-attachments\/assets\/|[^/]+\/[^/]+\/(raw|blob)\/)/;

/** The gh the place's project has, as the demo's git states say. */
function ghReady(m: Inside, r: Repo) {
  const s = work(m)?.git.get(r.project.id);
  if (s?.host === 'other' && !r.project.repo) throw new EngineError('unavailable', 'this project\'s remote is not on GitHub; set its repository in Project Settings');
  const state = gh(m).signedIn && s?.gh === 'signed-out' ? 'ready' : (s?.gh ?? 'ready');
  if (state === 'missing') throw new EngineError('unavailable', 'gh is not installed');
  if (state === 'signed-out') throw new EngineError('unavailable', 'gh is not signed in');
}
function busy(m: Inside, r: Repo) {
  return [...m.threads.values()].some((t) => t.shell.projectId === r.project.id && !t.shell.worktree && (m.runs.has(t.shell.id) || t.shell.run === 'working'));
}
function status(m: Inside): G.GhStatus {
  gh(m);
  return ghStatus(m.w);
}
function tell(m: Inside) {
  m.emit('github', { machineId: m.w.machineId, status: status(m) });
}

export async function handle(m: Inside, method: string, p: Record<string, unknown>): Promise<unknown> {
  // The demo's git states (and which projects' gh is signed out) are round 2's (mock/work.ts): made first, so every
  // layout sees the same.
  if (!work(m) && m.w.projects[0]) await (await import('./work')).handle(m as never, 'git.state', { projectId: m.w.projects[0].id }).catch(() => {});
  const place = p as G.GitPlace;
  switch (method) {
    case 'git.branchList': {
      const r = repoAt(m, place);
      const wt = place.threadId ? m.thread(place.threadId).shell.worktree : undefined;
      if (wt) {
        const mine = r.branches.find((b) => b.name === wt.branch);
        return { branches: r.branches.map((b) => ({ ...b, current: b === mine })), default: 'main', worktree: true, dirty: m.thread(place.threadId!).files.length };
      }
      return { branches: structuredClone(r.branches), default: 'main', dirty: work(m)?.git.get(r.project.id)?.dirty ? 3 : 0 };
    }
    case 'git.switch': {
      const r = repoAt(m, place);
      const q = p as unknown as G.GitSwitchParams;
      if (!q.branch || q.branch.startsWith('-') || q.branch.includes('..') || /\s/.test(q.branch)) throw new EngineError('bad-request', `not a branch or commit: ${q.branch}`);
      if (place.threadId && m.thread(place.threadId).shell.worktree && !(q.create && q.stay)) throw new EngineError('conflict', 'this thread works in a worktree of its own, which stays on its branch');
      if (busy(m, r) && !(q.create && q.stay)) throw new EngineError('conflict', 'a thread is working in this folder; stop it or wait for it first');
      const now = m.now();
      const cur = r.branches.find((b) => b.current)!;
      if (q.create) {
        if (r.branches.some((b) => b.name === q.branch)) throw new EngineError('conflict', `fatal: a branch named '${q.branch}' already exists`);
        const b: G.BranchInfo = { name: q.branch, current: !q.stay, remote: false, at: now, subject: cur.subject, against: 'main', ahead: cur.ahead, behind: cur.behind };
        if (!q.stay) cur.current = false;
        r.branches.splice(q.stay ? 1 : 0, 0, b);
      } else {
        let b = r.branches.find((x) => x.name === q.branch);
        if (!b) throw new EngineError('not-found', `no branch ${q.branch}`);
        if (b.remote) {
          const local = q.branch.slice(q.branch.indexOf('/') + 1);
          b = r.branches.find((x) => x.name === local && !x.remote) ?? (r.branches.push({ name: local, current: false, remote: false, at: b.at, subject: b.subject, upstream: q.branch, against: q.branch, ahead: 0, behind: 0 }), r.branches.at(-1)!);
        }
        cur.current = false;
        b.current = true;
        r.branches.sort((a, c) => Number(c.current) - Number(a.current) || Number(a.remote) - Number(c.remote) || c.at - a.at);
      }
      const now2 = r.branches.find((b) => b.current)!.name;
      r.project.branch = now2;
      m.emit('project', { project: r.project });
      const g = work(m)?.git.get(r.project.id);
      if (g) {
        g.branch = now2;
        m.emit('git', { projectId: r.project.id, git: g });
      }
      if (place.threadId) m.notice(m.thread(place.threadId), 'switched', { detail: now2 });
      return {};
    }
    case 'git.stashes':
      return { stashes: structuredClone(repoAt(m, place).stashes) };
    case 'git.stash': {
      const r = repoAt(m, place);
      const q = p as unknown as G.GitStashParams;
      if (q.action === 'push') {
        if (busy(m, r)) throw new EngineError('conflict', 'a thread is working in this folder; stop it or wait for it first');
        const g = work(m)?.git.get(r.project.id);
        if (!g?.dirty) throw new EngineError('conflict', 'there is nothing to stash');
        const branch = r.branches.find((b) => b.current)?.name;
        r.stashes.unshift({ id: Math.random().toString(16).slice(2).padEnd(40, '0'), index: 0, message: q.message?.trim() || `WIP on ${branch}: ${r.history[0].short} ${r.history[0].subject}`, at: m.now(), branch, files: ['src/usage/UsageMeter.kt', 'README.md'] });
        g.dirty = false;
        m.emit('git', { projectId: r.project.id, git: g });
      } else {
        const k = r.stashes.findIndex((s) => s.id === q.id);
        if (k < 0) throw new EngineError('not-found', 'that stash is gone');
        if (q.action !== 'drop' && busy(m, r)) throw new EngineError('conflict', 'a thread is working in this folder; stop it or wait for it first');
        if (q.action !== 'apply') r.stashes.splice(k, 1);
        if (q.action !== 'drop') {
          const g = work(m)?.git.get(r.project.id);
          if (g) {
            g.dirty = true;
            m.emit('git', { projectId: r.project.id, git: g });
          }
        }
      }
      r.stashes.forEach((s, i) => (s.index = i));
      return { stashes: structuredClone(r.stashes) };
    }
    case 'git.history': {
      const r = repoAt(m, place);
      const q = p as unknown as G.GitHistoryParams;
      if (!(q.limit >= 1 && q.limit <= 500)) throw new EngineError('bad-request', 'limit is 1 to 500');
      let list = r.history;
      if (!q.all) {
        // HEAD's history: what its first commit reaches.
        const by = new Map(list.map((c) => [c.id, c]));
        const seen = new Set<string>();
        const stack = [list.find((c) => c.refs?.some((x) => x.startsWith('HEAD ->'))) ?? list[0]];
        while (stack.length) {
          const c = stack.pop()!;
          if (seen.has(c.id)) continue;
          seen.add(c.id);
          for (const pp of c.parents) if (by.has(pp)) stack.push(by.get(pp)!);
        }
        list = list.filter((c) => seen.has(c.id));
      }
      const skip = q.skip ?? 0;
      return { commits: structuredClone(list.slice(skip, skip + q.limit)), more: list.length > skip + q.limit };
    }
    case 'git.show': {
      const r = repoAt(m, place);
      const id = String(p.id);
      const c = r.history.find((x) => x.id === id || x.short === id || x.id.startsWith(id));
      if (!c) throw new EngineError('not-found', `no commit ${id}`);
      const n = hash(c.id);
      const files: G.CommitFile[] = c.parents.length
        ? FILES.slice(n % 4, (n % 4) + 1 + (n % 3)).map((path, i) => ({ path, status: i === 2 ? 'added' : 'modified', add: 3 + ((n >>> (i + 2)) % 30), del: (n >>> (i + 5)) % 9 }))
        : [{ path: 'README.md', status: 'added', add: 3, del: 0 }];
      return { commit: { ...structuredClone(c), body: c.subject.startsWith('Merge') ? '' : 'Reads the window\'s numbers once, when they change, rather than on every frame.\n\nThe meter keeps its own colours for the dark theme.', files } };
    }
    case 'git.showFile': {
      const id = String(p.id);
      const lines = diffLines(`${id}:${p.path}`, 6 + (hash(id) % 10), 2 + (hash(id) % 4));
      return { lines, total: lines.length };
    }
    case 'git.conflicts':
      return structuredClone(repoAt(m, place).conflicts);
    case 'git.resolve': {
      const r = repoAt(m, place);
      const q = p as unknown as G.GitResolveParams;
      if (busy(m, r)) throw new EngineError('conflict', 'a thread is working in this folder; stop it or wait for it first');
      const k = r.conflicts.files.findIndex((f) => f.path === q.path);
      if (k < 0) throw new EngineError('conflict', `${q.path} has no conflict now`);
      if (r.conflicts.files[k].seen !== q.seen) throw new EngineError('conflict', 'the file changed since it was read; read it again');
      if (q.picks && q.picks.length !== r.conflicts.files[k].conflicts) throw new EngineError('bad-request', `the file has ${r.conflicts.files[k].conflicts} conflicts and ${q.picks.length} picks were given`);
      r.conflicts.files.splice(k, 1);
      return structuredClone(r.conflicts);
    }
    case 'git.mergeEnd': {
      const r = repoAt(m, place);
      if (!r.conflicts.op) throw new EngineError('conflict', 'nothing is stopped part way');
      if (p.end === 'continue' && r.conflicts.files.length) throw new EngineError('conflict', `${r.conflicts.files.length} files still have conflicts`);
      r.conflicts = { files: [] };
      return {};
    }
    case 'gh.prs': {
      const r = repoAt(m, place);
      ghReady(m, r);
      const st = String(p.state);
      const prs = r.prs.filter((x) => st === 'all' || (st === 'open' ? x.state === 'open' || x.state === 'draft' : st === 'done' ? x.state === 'closed' || x.state === 'merged' : x.state === st));
      const start = Number(p.after ?? 0);
      const end = start + Number(p.limit);
      return {
        ...(end < prs.length ? { next: String(end) } : {}),
        repo: r.project.repo ?? r.page.repo,
        prs: prs.slice(start, end).map(({ repo: _r, body: _b, createdAt: _c, mergeable: _m, checkRuns: _k, files: _f, events: _e, lineComments: _l, mine: _x, ...row }) => row),
      };
    }
    case 'gh.pr': {
      const r = repoAt(m, place);
      ghReady(m, r);
      const x = r.prs.find((y) => y.number === Number(p.number));
      if (!x) throw new EngineError('conflict', `GraphQL: Could not resolve to a PullRequest with the number of ${p.number}.`);
      return { pr: { ...structuredClone(x), mine: x.author === 'sam' } };
    }
    case 'gh.prFile': {
      const r = repoAt(m, place);
      ghReady(m, r);
      const x = r.prs.find((y) => y.number === Number(p.number));
      const f = x?.files.find((y) => y.path === p.path);
      if (!f) return { lines: [], total: 0 };
      const lines = diffLines(`${p.number}:${f.path}`, f.add, f.del);
      return { lines, total: lines.length };
    }
    case 'gh.prAct': {
      const r = repoAt(m, place);
      ghReady(m, r);
      const q = p as unknown as G.GhPrActParams;
      const x = r.prs.find((y) => y.number === q.number);
      if (!x) throw new EngineError('conflict', 'no such pull request');
      const body = q.body?.trim();
      const now = m.now();
      await new Promise((ok) => m.later(() => ok(undefined), m.opts.still ? 0 : 350 * m.opts.speed));
      if (q.action === 'comment') {
        if (!body) throw new EngineError('bad-request', 'a comment needs words');
        x.events.push({ kind: 'comment', at: now, author: 'sam', body });
        x.comments++;
      } else if (q.action === 'approve' || q.action === 'request-changes') {
        if (q.action === 'request-changes' && !body) throw new EngineError('bad-request', 'asking for changes needs words');
        if (x.author === 'sam') throw new EngineError('conflict', `failed to create review: GraphQL: Can not ${q.action === 'approve' ? 'approve' : 'request changes on'} your own pull request (addPullRequestReview)`);
        x.events.push({ kind: 'review', at: now, author: 'sam', review: q.action === 'approve' ? 'approved' : 'changes', ...(body ? { body } : {}) });
        x.review = q.action === 'approve' ? 'approved' : 'changes';
      } else if (q.action === 'merge') {
        if (x.state !== 'open') throw new EngineError('conflict', `Pull request #${x.number} is not open`);
        if (x.mergeable === 'conflicts') throw new EngineError('conflict', `Pull request #${x.number} is not mergeable: the merge commit cannot be cleanly created.`);
        x.state = 'merged';
        x.at = now;
        for (const t of m.threads.values())
          if (t.shell.pr?.number === x.number && t.shell.projectId === r.project.id) {
            t.shell.pr = { ...t.shell.pr, state: 'merged' };
            if (m.w.settings?.autoDone?.merged && (await import('./filing')).finishable(t, true)) {
              t.shell.done = true;
              t.doneAt = now;
            }
            delete t.shell.prWatch;
            m.notice(t, 'pr-merged', { detail: String(x.number) });
            m.touch(t, false);
          }
      } else if (q.action === 'ready') {
        if (x.state !== 'draft') throw new EngineError('conflict', 'it is not a draft');
        x.state = 'open';
      } else throw new EngineError('bad-request', 'an unknown action');
      return {};
    }
    case 'gh.issues': {
      const r = repoAt(m, place);
      ghReady(m, r);
      const st = String(p.state);
      const issues = r.issues.filter((i) => st === 'all' || (st === 'open' ? i.open : !i.open));
      const start = Number(p.after ?? 0);
      const end = start + Number(p.limit);
      return {
        ...(end < issues.length ? { next: String(end) } : {}),
        repo: r.project.repo ?? r.page.repo,
        issues: issues.slice(start, end).map(({ repo: _r, body: _b, createdAt: _c, events: _e, ...row }) => row),
      };
    }
    case 'gh.issue': {
      const r = repoAt(m, place);
      ghReady(m, r);
      const i = r.issues.find((y) => y.number === Number(p.number));
      // Round 16 (ghlinks): any repository's pull request read as an issue comes back with its pull request's address.
      const asPr = place.repo ? r.prs.find((y) => y.number === Number(p.number)) : undefined;
      if (!i && asPr) return { issue: { number: asPr.number, title: asPr.title, open: asPr.state === 'open', author: asPr.author, at: asPr.at, url: asPr.url, comments: 0, labels: [], repo: asPr.repo, body: asPr.body, createdAt: asPr.createdAt, events: [] } };
      if (!i) throw new EngineError('conflict', `GraphQL: Could not resolve to an issue with the number of ${p.number}.`);
      return { issue: structuredClone(i) };
    }
    case 'gh.issueComment': {
      const r = repoAt(m, place);
      ghReady(m, r);
      const i = r.issues.find((y) => y.number === Number(p.number));
      const body = String(p.body ?? '').trim();
      if (!body) throw new EngineError('bad-request', 'a comment needs words');
      if (!i) throw new EngineError('conflict', 'no such issue');
      i.events.push({ kind: 'comment', at: m.now(), author: 'sam', body });
      i.comments++;
      return {};
    }
    case 'gh.repo': {
      const r = repoAt(m, place);
      ghReady(m, r);
      return { repo: { ...structuredClone(r.page), ...(r.project.repo ? { repo: r.project.repo, url: `https://github.com/${r.project.repo}` } : {}) } };
    }
    case 'gh.image': {
      const url = String(p.url ?? '');
      if (!PIC_HOSTS.test(url)) throw new EngineError('bad-request', "only a picture on GitHub's own hosts");
      if (/gone/.test(url)) throw new EngineError('unavailable', 'GitHub answered 404');
      return imageOf(url);
    }
    case 'gh.peek': {
      const refs = (p.refs ?? []) as G.GhPeekRef[];
      if (refs.length > 16) throw new EngineError('bad-request', 'at most 16');
      if (gh(m).out) throw new EngineError('unavailable', 'gh is not signed in');
      const items = refs.map((x): G.GhPeek => {
        try {
          const r = foreignAt(m, x.repo);
          if (x.number == null) return { repo: x.repo, kind: 'repo', title: r.page.description };
          const pr = r.prs.find((y) => y.number === x.number);
          if (pr) return { repo: x.repo, number: x.number, kind: 'pr', state: pr.state, title: pr.title };
          const i = r.issues.find((y) => y.number === x.number);
          if (i) return { repo: x.repo, number: x.number, kind: 'issue', state: i.open ? 'open' : 'closed', title: i.title };
          // The demo's other numbers: a merged pull request (her picture 12's React Hooks among them).
          if (x.number > 100) return { repo: x.repo, number: x.number, kind: 'pr', state: 'merged', title: x.number === 13968 ? 'React Hooks' : `A merged change (#${x.number})` };
        } catch {
          /* private: GitHub doesn't show it */
        }
        return { repo: x.repo, number: x.number, kind: 'none' };
      });
      return { items };
    }
    case 'gh.status':
      return status(m);
    case 'gh.signIn': {
      const g = gh(m);
      if (g.signIn && (g.signIn.state === 'starting' || g.signIn.state === 'waiting')) return status(m);
      const id = `g-${Math.random().toString(36).slice(2, 8)}`;
      g.signIn = { id, state: 'starting' };
      const step = (fn: () => void, ms: number) => m.later(() => g.signIn?.id === id && (fn(), tell(m)), ms * m.opts.speed);
      if (m.opts.still) g.signIn = { id, state: 'waiting', code: '4F7A-92C1', url: 'https://github.com/login/device' };
      else {
        step(() => (g.signIn = { id, state: 'waiting', code: '4F7A-92C1', url: 'https://github.com/login/device' }), 700);
        step(() => {
          g.signIn = { id, state: 'signed-in' };
          g.signedIn = true;
          g.out = false;
          for (const [pid, s] of work(m)?.git ?? []) if (s.gh === 'signed-out') m.emit('git', { projectId: pid, git: { ...s, gh: 'ready' } });
        }, 9000);
      }
      return status(m);
    }
    case 'gh.signInCancel': {
      const g = gh(m);
      if (g.signIn && (g.signIn.state === 'starting' || g.signIn.state === 'waiting')) g.signIn = { id: g.signIn.id, state: 'cancelled' };
      tell(m);
      return status(m);
    }
    case 'gh.signOut': {
      const g = gh(m);
      g.signedIn = false;
      g.out = true;
      delete g.signIn;
      tell(m);
      return status(m);
    }
    case 'pr.watch': {
      const q = p as unknown as G.PrWatchParams;
      const t = m.thread(q.threadId);
      if (q.off) {
        delete t.shell.prWatch;
        m.touch(t, false);
        return {};
      }
      const number = q.number ?? t.shell.pr?.number;
      if (!number) throw new EngineError('bad-request', 'the thread has no pull request: name one');
      const r = repoAt(m, { threadId: q.threadId });
      ghReady(m, r);
      const x = r.prs.find((y) => y.number === number);
      t.shell.prWatch = { number, tellAgent: !!q.tellAgent, mergeWhenGreen: !!q.mergeWhenGreen, since: m.now(), looked: m.now(), checks: x?.checks ?? t.shell.pr?.checks ?? 'pending' };
      m.touch(t, false);
      return { watch: structuredClone(t.shell.prWatch) };
    }
  }
  throw new EngineError('bad-request', method);
}

/** project.update's repo (SHELL-49): owner/name or a GitHub address of it; "" clears it. */
export function setRepo(pr: P.Project, repo: string) {
  const r = repo.trim().replace(/^https:\/\/github\.com\//, '').replace(/\.git$/, '').replace(/\/$/, '');
  if (r && !/^[A-Za-z0-9-]{1,39}\/[A-Za-z0-9._-]{1,100}$/.test(r)) throw new EngineError('bad-request', `not a GitHub repository: ${repo}`);
  if (r) pr.repo = r;
  else delete pr.repo;
}
