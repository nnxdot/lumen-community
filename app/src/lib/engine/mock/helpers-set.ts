// The helpers data set (`?data=helpers`, HELPERS.md): the demo, with the drawing's thread (polish10-mine/pC) whose
// agent started three sub-agents and waits on them with a dev server left running, a thread that has gone quiet,
// and a worst case: a dozen sub-agents with long names and jobs, failed and stopped ones, a long command it waits
// on, and an edit whose change is longer than a step keeps.
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { blankShell, type MockThread, type World } from './world';
import { handbackThreads } from './handback-set';

const S = 1000,
  M = 60 * S;

const EDIT: P.DiffLine[] = [
  { kind: 'hunk', text: '@@ -14,9 +14,14 @@ class ThreadStore(private val db: Database) {' },
  { kind: 'context', old: 14, new: 14, text: '  private val rows = mutableListOf<ThreadRow>()' },
  { kind: 'context', old: 15, new: 15, text: '' },
  { kind: 'del', old: 16, text: '  fun all(): List<ThreadRow> = db.threads().map(::ThreadRow)' },
  { kind: 'add', new: 16, text: '  /** One page of rows, `size` from `from`, newest first. */' },
  { kind: 'add', new: 17, text: '  fun page(from: Int, size: Int = PAGE): List<ThreadRow> =' },
  { kind: 'add', new: 18, text: '    db.threads(offset = from, limit = size).map(::ThreadRow)' },
  { kind: 'add', new: 19, text: '' },
  { kind: 'add', new: 20, text: '  val total: Int get() = db.threadCount()' },
  { kind: 'context', old: 17, new: 21, text: '' },
  { kind: 'context', old: 18, new: 22, text: '  fun get(id: String): ThreadRow? = rows.find { it.id == id }' },
  { kind: 'hunk', text: '@@ -40,3 +44,3 @@' },
  { kind: 'del', old: 40, text: '  companion object { const val PAGE = 200 }' },
  { kind: 'add', new: 44, text: '  companion object { const val PAGE = 60 }' },
];

function longDiff(): P.DiffLine[] {
  const out: P.DiffLine[] = [{ kind: 'hunk', text: '@@ -1,0 +1,400 @@' }];
  for (let i = 1; i < 400; i++) out.push({ kind: 'add', new: i, text: `    assertEquals(${i}, list.rowAt(${i}).position) // row ${i} of the 9,000-row fixture, which must keep its place` });
  return out;
}

export function helpersWorld(now = Date.now()): World {
  const w = demo(now);
  const at = (ago: number) => now - ago;
  const paged = w.threads.find((t) => t.shell.id === 't-paged')!;
  paged.shell = {
    ...paged.shell,
    attention: { kind: 'working', at: at(3 * M), startedAt: at(72 * S), detail: 'npm run dev' },
    waitingOn: { agents: 2, commands: 1, what: 'npm run dev', since: at(40 * S) },
  };
  paged.resume = undefined;
  const a = paged.entries.find((e) => e.type === 'agent') as P.AgentEntry;
  a.text = "That is three separate jobs, so I started a sub-agent for each. I'll put what they find together when they finish.";
  a.plan = undefined;
  a.steps = [
    { id: 's-h1', kind: 'read', state: 'ok', startedAt: at(80 * S), ms: 600, path: 'ThreadList.kt' },
    { id: 's-h2', kind: 'edit', state: 'ok', startedAt: at(78 * S), ms: 2100, path: 'ThreadStore.kt', add: 6, del: 2, diff: EDIT },
    { id: 's-h3', kind: 'run', state: 'running', startedAt: at(75 * S), command: 'npm run dev', detail: 'Start the dev server', background: true },
    { id: 'ag-explore', kind: 'agent', state: 'running', startedAt: at(72 * S), title: 'Explore', detail: 'Find where the thread list loads its rows', background: true },
    { id: 'ag-e1', kind: 'search', state: 'ok', startedAt: at(70 * S), ms: 900, detail: 'loadThreads', parent: 'ag-explore' },
    { id: 'ag-e2', kind: 'read', state: 'ok', startedAt: at(68 * S), ms: 400, path: 'ThreadRepository.kt', parent: 'ag-explore' },
    { id: 'ag-e3', kind: 'read', state: 'ok', startedAt: at(60 * S), ms: 300, path: 'ThreadStore.kt', parent: 'ag-explore' },
    { id: 'ag-e4', kind: 'search', state: 'ok', startedAt: at(50 * S), ms: 700, detail: 'pageSize', parent: 'ag-explore' },
    { id: 'ag-e5', kind: 'read', state: 'ok', startedAt: at(40 * S), ms: 500, path: 'PagedSource.kt', parent: 'ag-explore' },
    { id: 'ag-e6', kind: 'read', state: 'ok', startedAt: at(30 * S), ms: 400, path: 'ThreadListTest.kt', parent: 'ag-explore' },
    { id: 'ag-e7', kind: 'read', state: 'running', startedAt: at(4 * S), path: 'ThreadList.kt', parent: 'ag-explore' },
    { id: 'ag-tests', kind: 'agent', state: 'running', startedAt: at(72 * S), title: 'Tests', detail: 'Write PagedListTest against the 9,000-row fixture', background: true },
    ...Array.from({ length: 11 }, (_, i): P.Step => ({ id: `ag-t${i}`, kind: i % 3 === 0 ? 'read' : i % 3 === 1 ? 'edit' : 'search', state: 'ok', startedAt: at((70 - i * 5) * S), ms: 800 + i * 120, path: i % 3 === 2 ? undefined : i % 3 === 0 ? 'PagedListTest.kt' : 'Fixtures.kt', detail: i % 3 === 2 ? 'rowAt' : undefined, parent: 'ag-tests' })),
    { id: 'ag-t11', kind: 'run', state: 'running', startedAt: at(12 * S), command: './gradlew :shared:desktopTest --tests PagedListTest', parent: 'ag-tests' },
    { id: 'ag-phone', kind: 'agent', state: 'ok', startedAt: at(72 * S), ms: 38_000, title: 'Phone check', detail: 'See that scroll keeps its place on the phone build', background: true, answer: 'It holds on the phone and on both pages of the Fold.\n\nScrolling to row 4,200 and back keeps the same row at the top; a page that lands while scrolling moves nothing.' },
    ...Array.from({ length: 5 }, (_, i): P.Step => ({ id: `ag-p${i}`, kind: i === 4 ? 'run' : 'read', state: 'ok', startedAt: at((70 - i * 6) * S), ms: 1200, path: i === 4 ? undefined : 'PThread.svelte', command: i === 4 ? 'npm run android -- --fold' : undefined, parent: 'ag-phone' })),
  ];

  // A thread whose agent has said nothing for 17 minutes.
  w.threads.push(thread(w, 't-quiet', 'Migrate the relay tests to the new runner', at(20 * M), {
    quietSince: at(17 * M),
    attention: { kind: 'working', at: at(20 * M), startedAt: at(20 * M), detail: 'python3 -m pytest Relay' },
  }, [
    { id: 'q1', kind: 'read', state: 'ok', startedAt: at(19 * M), ms: 500, path: 'Relay/test_lumen_relay.py' },
    { id: 'q2', kind: 'run', state: 'ok', startedAt: at(18 * M), ms: 41_000, command: 'python3 -m pytest Relay -x', output: ['collected 348 items', '348 passed in 39.2s'] },
  ], 'I moved the first file over. Running the whole suite next.'));

  // The worst case: a dozen sub-agents, long words, every state, a long command it waits on and a long change.
  const long = 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/account/AccountKeyCoreWithEveryDeviceKeptInOrder.kt';
  const subs: P.Step[] = [];
  for (let i = 0; i < 12; i++) {
    const state: P.Step['state'] = i < 5 ? 'running' : i < 8 ? 'ok' : i < 10 ? 'failed' : 'stopped';
    const id = `wa-${i}`;
    subs.push({
      id,
      kind: 'agent',
      state,
      startedAt: at((300 - i * 10) * S),
      ms: state === 'running' ? undefined : 40_000 + i * 9000,
      title: i === 0 ? 'general-purpose-with-a-very-long-sub-agent-type-name' : i % 2 ? 'Explore' : 'Agent',
      detail: i === 1 ? 'Read every file under Compose/shared/src/commonMain and list each place a thread row is drawn, measured or cached, with its file and line' : `Job ${i + 1}: check ${long}`,
      background: true,
      answer: state === 'ok' ? 'Found 41 places. The row is measured in three of them and cached in one, ThreadRowCache.kt line 88, which never drops a row once drawn.' : state === 'failed' ? 'error: java.lang.OutOfMemoryError: Java heap space while compiling :shared:compileKotlinDesktop with 4 GB; raise org.gradle.jvmargs' : undefined,
      why: state === 'stopped' ? 'Stopped with the turn, when you stopped it.' : undefined,
    });
    if (i < 6) for (let k = 0; k < (i === 0 ? 30 : 3); k++) subs.push({ id: `${id}-${k}`, kind: k % 2 ? 'read' : 'run', state: state === 'running' && k === (i === 0 ? 29 : 2) ? 'running' : 'ok', startedAt: at((290 - i * 10 - k) * S), ms: 400, path: k % 2 ? long : undefined, command: k % 2 ? undefined : `./gradlew :shared:desktopTest --tests 'fyi.nnx.lumen.store.account.AccountKeyCoreTest.${'a'.repeat(30)}${k}'`, parent: id });
  }
  w.threads.push(thread(w, 't-worst-helpers', 'Every sub-agent at once, with the longest words they can have, to see what breaks first', at(6 * M), {
    waitingOn: { agents: 5, commands: 2, what: `./Scripts/relay-herd.sh --clients 150 --deadline 0.75 --port 0 && python3 -m unittest test_lumen_relay.RetryTests.test_backoff_doubles_with_full_jitter`, since: at(5 * M) },
    attention: { kind: 'working', at: at(6 * M), startedAt: at(6 * M) },
  }, [
    { id: 'wx-1', kind: 'edit', state: 'ok', startedAt: at(310 * S), ms: 2100, path: long, add: 512, del: 0, diff: longDiff(), diffMore: 113 },
    { id: 'wx-2', kind: 'run', state: 'running', startedAt: at(305 * S), background: true, command: './Scripts/relay-herd.sh --clients 150 --deadline 0.75 --port 0 && python3 -m unittest test_lumen_relay.RetryTests.test_backoff_doubles_with_full_jitter' },
    { id: 'wx-3', kind: 'run', state: 'running', startedAt: at(300 * S), background: true, watch: true, command: 'gh pr checks 12 --watch', detail: 'gh pr checks 12 on aleksandra/relay-retry-backoff-with-full-jitter-and-a-30s-cap' },
    ...subs,
  ], 'Twelve jobs, so twelve sub-agents.'));
  // r17-subagents: pictures 32 to 39.
  w.threads.push(...handbackThreads(w, now));
  return w;
}

function thread(w: World, id: string, title: string, at: number, over: Partial<P.ThreadShell>, steps: P.Step[], text: string): MockThread {
  return {
    shell: blankShell(id, { agentId: 'claude', model: 'opus-5-5', machineId: w.machineId, projectId: 'p-lumen', title, run: 'working', updatedAt: at, ...over }, at),
    entries: [
      { type: 'user', id: `${id}-u`, at, text: title },
      { type: 'agent', id: `${id}-a`, at, agentId: 'claude', model: 'opus-5-5', state: 'working', text, steps },
    ],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  };
}
