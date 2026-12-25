// The activity data set (`?data=activity`, r12-activity): the demo, with the drawings' turns (concept 1: working with
// a step running, finished, and 40 steps with one failed), the hints (concept 6: every notice kind, with and without
// what a change came from), and three more instances of Claude Code, each with its tint and its threads (concept 11).
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { blankShell, type MockThread, type World } from './world';

const S = 1000,
  M = 60 * S;

const LONG_PATH = 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/account/AccountKeyCoreWithEveryDeviceKeptInOrder.kt';

/** (6) The change an edit carries, opened from its step into a card with the file's tools. */
const UPLOAD_DIFF: P.DiffLine[] = [
  { kind: 'hunk', text: '@@ -41,6 +41,9 @@ export function nextDelay(tries: number) {' },
  { kind: 'context', old: 41, new: 41, text: 'export function nextDelay(tries: number) {' },
  { kind: 'del', old: 42, text: '  return 1000 * 2 ** tries;' },
  { kind: 'add', new: 42, text: '  const base = Math.min(30_000, 1000 * 2 ** tries);' },
  { kind: 'add', new: 43, text: '  // Full jitter: anywhere from nothing to the capped wait.' },
  { kind: 'add', new: 44, text: '  return Math.random() * base;' },
  { kind: 'add', new: 45, text: '' },
  { kind: 'context', old: 43, new: 46, text: '}' },
];

/** The drawing's steps, `run` the last one's state. */
function drawn(at: (ago: number) => number, run: 'running' | 'ok'): P.Step[] {
  return [
    { id: 'a1', kind: 'read', state: 'ok', startedAt: at(70 * S), ms: 120, path: 'src/upload.ts' },
    { id: 'a2', kind: 'read', state: 'ok', startedAt: at(69 * S), ms: 90, path: 'src/retry.ts' },
    { id: 'a3', kind: 'read', state: 'ok', startedAt: at(68 * S), ms: 80, path: 'test/upload.test.ts' },
    { id: 'a4', kind: 'search', state: 'ok', startedAt: at(66 * S), ms: 310, title: 'backoff', detail: '3 matches in 2 files' },
    // Round 17: a thought with its thinking, as the engine keeps it (detail its first words, answer all of it).
    { id: 'a5', kind: 'think', state: 'ok', startedAt: at(64 * S), ms: 4200, detail: 'The retry waits a fixed second each time, so three uploads that fail together retry together.', answer: 'The retry waits a fixed second each time, so three uploads that fail together retry together.\n\nA backoff that doubles from 200 ms with some jitter spreads them out. The test already fakes the clock, so I can check the waits exactly: 200, 400, 800, and never past the 5 s cap.\n\nI will change retry.ts only, and add one test for the cap.' },
    { id: 'a6', kind: 'fetch', state: 'ok', startedAt: at(58 * S), ms: 1300, detail: 'example.com/docs' },
    { id: 'a7', kind: 'tool', state: 'ok', startedAt: at(55 * S), ms: 600, title: 'mcp__github__get_issue', detail: 'issue 412' },
    { id: 'a8', kind: 'write', state: 'ok', startedAt: at(50 * S), ms: 12, path: 'notes.md', add: 4, del: 0 },
    { id: 'a9', kind: 'edit', state: 'ok', startedAt: at(45 * S), ms: 12, path: 'src/upload.ts', add: 4, del: 1, diff: UPLOAD_DIFF },
    { id: 'a10', kind: 'edit', state: 'ok', startedAt: at(40 * S), ms: 12, path: 'src/retry.ts', add: 12, del: 3 },
    run === 'running'
      ? { id: 'a11', kind: 'run', state: 'running', startedAt: at(8 * S), command: 'npm test', output: ['> lumen@1.0.0 test', '> vitest run', 'PASS test/upload.test.ts'] }
      : { id: 'a11', kind: 'run', state: 'ok', startedAt: at(20 * S), ms: 12 * S, command: 'npm test', exitCode: 0, output: ['PASS test/upload.test.ts', 'PASS test/retry.test.ts'] },
  ];
}

/** Forty steps, the last a failed command with its log. */
function forty(at: (ago: number) => number): P.Step[] {
  const out: P.Step[] = [];
  const kinds: P.Step['kind'][] = ['read', 'search', 'edit', 'run', 'read', 'think', 'edit'];
  for (let i = 0; i < 35; i++) {
    const kind = kinds[i % kinds.length];
    out.push({
      id: `f${i}`,
      kind,
      state: 'ok',
      startedAt: at((400 - i * 8) * S),
      ms: kind === 'run' ? 3000 + i * 500 : kind === 'think' ? 2400 : 200,
      ...(kind === 'read' ? { path: i === 0 ? LONG_PATH : `src/net/part${i}.ts` } : {}),
      ...(kind === 'search' ? { title: `retry${i}`, detail: `${i % 5} matches` } : {}),
      ...(kind === 'edit' ? { path: `src/net/part${i}.ts`, add: i, del: i % 3 } : {}),
      ...(kind === 'run' ? { command: `npm test -- part${i}`, exitCode: 0 } : {}),
    });
  }
  out.push(
    { id: 'f35', kind: 'edit', state: 'ok', startedAt: at(100 * S), ms: 12, path: 'src/net/client.ts', add: 22, del: 8 },
    { id: 'f36', kind: 'run', state: 'ok', startedAt: at(95 * S), ms: 134 * S, command: './gradlew build', exitCode: 0 },
    { id: 'f37', kind: 'read', state: 'ok', startedAt: at(40 * S), ms: 80, path: 'build/reports/tests/index.html' },
    { id: 'f38', kind: 'edit', state: 'ok', startedAt: at(35 * S), ms: 12, path: 'src/retry.ts', add: 3, del: 1 },
    { id: 'f39', kind: 'run', state: 'failed', startedAt: at(20 * S), ms: 9800, command: 'npm test', exitCode: 1, output: ['> lumen@1.0.0 test', 'FAIL test/retry.test.ts', '  ✕ stops growing at 30 s (12 ms)', '    Expected: 30000   Received: 32000'] },
  );
  return out;
}

export function activityWorld(now = Date.now()): World {
  const w = demo(now);
  const at = (ago: number) => now - ago;
  // Three more instances of Claude Code, each with the tint the engine gave it in the order they were added.
  const cc = w.agents.find((a) => a.id === 'claude')!;
  const inst = (own: string, name: string, tint: number): P.Agent => ({ ...structuredClone(cc), id: `claude~${own}`, name, base: 'claude', tint });
  const extra = [inst('2', 'Claude Code 2', 0), inst('work', 'Claude Code (work)', 1), inst('home', 'Claude Code (home)', 2)];
  w.agents.splice(w.agents.indexOf(cc) + 1, 0, ...extra);
  w.instances = extra.map((a) => ({ id: a.id, base: 'claude', name: a.name, home: `/Users/you/Library/Application Support/LumenNext/instances/${a.id.replace('~', '-')}`, env: ['CLAUDE_CONFIG_DIR'] }));
  for (const a of extra) w.usage.push({ agentId: a.id, readable: false, windows: [] });

  const thread = (id: string, title: string, ago: number, over: Partial<P.ThreadShell>, entries: P.Entry[]): MockThread => ({
    shell: blankShell(id, { agentId: 'claude', model: 'opus-5-5', machineId: w.machineId, projectId: 'p-lumen', title, updatedAt: at(ago), attention: { kind: 'finished', at: at(ago) }, ...over }, at(ago + M)),
    entries,
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  });
  const user = (id: string, text: string, ago: number): P.UserEntry => ({ type: 'user', id, at: at(ago), text });
  const reply = (id: string, ago: number, over: Partial<P.AgentEntry>): P.AgentEntry => ({ type: 'agent', id, at: at(ago), agentId: 'claude', model: 'opus-5-5', state: 'done', text: '', steps: [], ...over });
  const SAID = 'Backoff now doubles from 1 s with full jitter and stops growing at 30 s. Six new tests cover the cap and the reset after a good connection.';

  // Concept 1: working, a step running; finished; forty steps with one failed.
  w.threads.push(
    thread('t-act-run', 'Cap the retry backoff at 30 s', 0, { run: 'working', attention: { kind: 'working', at: at(62 * S), startedAt: at(62 * S), detail: 'npm test' } }, [
      user('ar-u', 'Cap the retry backoff at 30 s, with full jitter.', 63 * S),
      reply('ar-a', 62 * S, { state: 'working', steps: drawn(at, 'running') }),
    ]),
    {
      ...thread('t-act-done', 'Backoff with full jitter', 2 * M, { effort: 'high', change: { files: 3, add: 20, del: 4 } }, [
        user('ad-u', 'Make the backoff double with full jitter.', 4 * M),
        reply('ad-a', 4 * M, { steps: drawn(at, 'ok'), workedMs: 72 * S, text: SAID, effort: 'high' }),
      ]),
      // (6) Its changes, as the review lists them: the edit's file is one, so Viewed is the review's own mark.
      files: [
        { path: 'src/upload.ts', add: 4, del: 1, lines: UPLOAD_DIFF },
        { path: 'src/retry.ts', add: 12, del: 3 },
        { path: 'notes.md', add: 4, del: 0, status: 'added' },
      ],
    },
    thread('t-act-long', 'Fix the cap test', 5 * M, {}, [
      user('al-u', 'Run the whole build and fix what fails.', 12 * M),
      reply('al-a', 12 * M, { steps: forty(at), workedMs: 401 * S, text: "The cap test fails: the jitter is added after the cap, so a wait can reach 32 s. I'll move the cap after the jitter." }),
    ]),
  );

  // Concept 6: the hints, as drawn, then every other kind and the old notices without their from fields.
  const n = (id: string, notice: P.NoticeKind, ago: number, x: Partial<P.NoticeEntry> = {}): P.NoticeEntry => ({ type: 'notice', id, at: at(ago), notice, ...x });
  w.threads.push(
    thread('t-act-hints', 'Ask Codex to look it over', 1 * M, { agentId: 'codex', model: 'gpt-5-6-sol', access: 'fullAccess', effort: 'high' }, [
      user('ah-u', 'Cap the backoff at 30 s.', 20 * M),
      reply('ah-a', 20 * M, { text: 'Backoff now doubles from 1 s with full jitter and stops growing at 30 s.', workedMs: 40 * S }),
      n('ah-1', 'agent-changed', 19 * M, { agentId: 'codex', fromAgentId: 'claude', fromModel: 'opus-5-5', model: 'gpt-5-6-sol' }),
      n('ah-2', 'model-changed', 18 * M, { agentId: 'claude', fromModel: 'opus-5-5', model: 'sonnet-5-5' }),
      n('ah-3', 'access-changed', 17 * M, { access: 'fullAccess', fromAccess: 'acceptEdits' }),
      n('ah-4', 'effort-changed', 16 * M, { agentId: 'codex', fromEffort: 'medium', effort: 'high' }),
      n('ah-5', 'worktree-made', 15 * M, { detail: 'lumen/retry-backoff' }),
      n('ah-6', 'committed', 14 * M, { detail: '3f9a2c1' }),
      n('ah-7', 'pr-opened', 13 * M, { detail: '128' }),
      n('ah-8', 'stopped', 12 * M, { agentId: 'codex' }),
      n('ah-9', 'agent-changed', 11 * M, { agentId: 'claude~2', fromAgentId: 'claude', fromModel: 'opus-5-5', model: 'opus-5-5' }),
      n('ah-10', 'agent-changed', 10 * M, { agentId: 'codex', fromAgentId: 'claude~work', fromModel: 'sonnet-5-5', model: 'gpt-5-6-sol' }),
      n('ah-11', 'engine-restarted', 9 * M, { agentId: 'codex' }),
    ]),
    thread('t-act-kinds', 'Every kind of hint', 3 * M, { agentId: 'codex', model: 'gpt-5-6-sol' }, [
      user('ak-u', 'Show every hint.', 30 * M),
      n('ak-1', 'agent-changed', 29 * M, { agentId: 'codex' }),
      n('ak-2', 'access-changed', 28 * M, { access: 'auto' }),
      n('ak-3', 'access-changed', 27 * M, { access: 'plan', fromAccess: 'fullAccess', applies: 'now' }),
      n('ak-4', 'access-changed', 26 * M, { access: 'fullAccess', fromAccess: 'auto', applies: 'next' }),
      n('ak-5', 'model-changed', 25 * M, { agentId: 'codex', model: 'gpt-5-6-mini' }),
      n('ak-6', 'effort-changed', 24 * M, { agentId: 'codex', effort: 'low' }),
      n('ak-7', 'access-held', 23 * M, { agentId: 'codex', access: 'acceptEdits', detail: 'rm -rf build' }),
      n('ak-8', 'retried', 22 * M),
      n('ak-9', 'merged', 21 * M),
      n('ak-10', 'discarded', 20 * M),
      n('ak-11', 'pushed', 19 * M, { detail: 'lumen/retry-backoff' }),
      n('ak-12', 'reverted', 18 * M, { detail: 'src/retry.ts' }),
      n('ak-13', 'budget-stopped', 17 * M, { detail: "This month's budget for Codex is spent. Raise it in Spending." }),
      n('ak-14', 'pr-watch', 16 * M, { detail: '#128: checks failed (build)' }),
      n('ak-15', 'pr-merged', 15 * M, { detail: '128' }),
      n('ak-16', 'switched', 14 * M, { detail: 'main' }),
      n('ak-17', 'setup-ran', 13 * M, { detail: 'setup.sh' }),
      n('ak-18', 'setup-failed', 12 * M, { detail: '2' }),
      n('ak-19', 'setup-held', 11 * M),
      n('ak-20', 'agent-changed', 10 * M, { agentId: 'claude~home', fromAgentId: 'claude~2', fromModel: 'fable-5-2', model: 'sonnet-5-5' }),
    ]),
  );

  // Concept 11: a thread for each instance, so a row, the composer and a reply show it.
  for (const [i, a] of extra.entries()) {
    w.threads.push(
      thread(`t-act-${a.id.split('~')[1]}`, `${a.name}: the relay tests`, (6 + i) * M, { agentId: a.id }, [
        user(`ai${i}-u`, 'Run the relay tests.', (7 + i) * M),
        reply(`ai${i}-a`, (7 + i) * M, { agentId: a.id, text: 'All 348 pass.', workedMs: 41 * S, steps: [{ id: `ai${i}-1`, kind: 'run', state: 'ok', startedAt: at((7 + i) * M), ms: 41 * S, command: 'python3 -m pytest Relay -x' }] }),
      ]),
    );
  }
  return w;
}
