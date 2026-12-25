// The other data sets: worst (docs/prototype/src/worst.js), empty, one and big.
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { helpersWorld } from './helpers-set';
export { catalogue } from './catalogue-r12';
export { boatWorld } from './boat';
import { activityWorld } from './activity-set';
import { agentsWorld } from './agents-r13-set';
import { mcpWorld } from './mcp-set';
import { orderWorld } from './order-set';
import { longWorld } from './long-thread';
import { agent, blankShell, type MockThread, type World } from './world';

const M = 60_000,
  H = 60 * M,
  D = 24 * H;

export type DataName = 'demo' | 'worst' | 'empty' | 'one' | 'big' | 'fresh' | 'helpers' | 'activity' | 'agents' | 'mcp' | 'order' | 'long';
export const DATA_NAMES: DataName[] = ['demo', 'worst', 'empty', 'one', 'big', 'fresh', 'helpers', 'activity', 'agents', 'mcp', 'order', 'long'];

export function world(name: DataName, now = Date.now()): World {
  switch (name) {
    case 'worst':
      return worst(now);
    case 'empty':
      return empty(now);
    case 'one':
      return one(now);
    case 'big':
      return big(now);
    case 'fresh':
      return fresh(now);
    case 'helpers':
      return helpersWorld(now);
    case 'activity':
      return activityWorld(now);
    // r13-agents: Devin, Pi and agents' own environment values.
    case 'agents':
      return agentsWorld(now);
    // r16-mcp: her servers and a turn that used them.
    case 'mcp':
      return mcpWorld(now);
    // r24-reply: replies that carry each step's place among their words.
    case 'order':
      return orderWorld(now);
    // Round 29 (lane phone, 141): one long OpenCode thread, working.
    case 'long':
      return longWorld(now);
    default:
      return demo(now);
  }
}

const by = (w: World, id: string) => w.threads.find((t) => t.shell.id === id)!;

const LONG_CMD =
  'python3 -m unittest test_lumen_relay.RetryTests.test_backoff_doubles_with_full_jitter test_lumen_relay.RetryTests.test_backoff_caps_at_thirty_seconds test_lumen_relay.RetryTests.test_backoff_resets_after_a_good_connection && ./Scripts/relay-herd.sh --clients 150 --deadline 0.75 --port 0';
const BRANCH = 'aleksandra/relay-retry-backoff-with-full-jitter-and-a-30s-cap-after-cloudflare-restarts';
const MACHINE = "Aleksandra's MacBook Pro (M5 Max, 128 GB)";

function worst(now: number): World {
  const w = demo(now);
  const at = (ago: number) => now - ago;
  w.agents.push(
    agent('acp:q', 'Q', '', []),
    agent('acp:fox', '🦊 Fox', '', []),
  );
  const ag = w.agents.find((a) => a.id === 'antigravity')!;
  ag.installed = true;
  ag.models = [{ id: 'gemini-4-neon', name: 'Gemini 4 Neon · High reasoning, long context' }];
  ag.defaultModel = 'gemini-4-neon';
  // Claude Code's thirteen models, as the owner's own New thread listed them (POLISH.md 62).
  const cc = w.agents.find((a) => a.id === 'claude')!;
  cc.models = ['Opus 5.5', 'Fable 5.2', 'Sonnet 5.5', 'Haiku 5.5', 'Fable 5.1', 'Haiku 4.5', 'Sonnet 5', 'Opus 5', 'Fable 5', 'Opus 4.8', 'Opus 4.7', 'Opus 4.6', 'Sonnet 4.6'].map((m) => ({ id: m.toLowerCase().replace(/[^a-z0-9]+/g, '-'), name: m }));
  cc.efforts = ['low', 'medium', 'high', 'max'];
  w.machines[0].name = MACHINE;
  w.machines[1] = { id: 'm-j', name: 'J', os: 'linux', online: true, self: false };
  w.machines[2] = { id: 'm-buildbox', name: 'build-box-arm64-macos-27-ci-runner-03', os: 'mac', online: false, self: false };
  w.projects = [
    { ...w.projects[1], id: 'p-relay', name: 'lumen-relay-staging-eu-west-2', branch: BRANCH, working: 1 },
    { ...w.projects[0], id: 'p-docs', name: 'ドキュメント', path: '/Users/aleksandra/ドキュメント', color: '#4f7fd6', working: 0 },
    { ...w.projects[2], id: 'p-x', name: 'x', path: '/x', color: '#2f9e8f', working: 1 },
  ];
  // 1. A request with everything long.
  const relay = by(w, 't-relay');
  relay.shell.title = "Fix the relay's retry backoff when the server restarts behind Cloudflare and every phone reconnects at once";
  relay.shell.branch = BRANCH;
  relay.shell.attention = { ...relay.shell.attention, at: at(12 * D), detail: LONG_CMD };
  relay.shell.updatedAt = at(12 * D);
  const rp = relay.pending[0] as P.RequestPending;
  rp.command = LONG_CMD;
  rp.cwd = '~/Developer/lumen-worktrees/aleksandra-relay-retry-backoff-with-full-jitter/Relay/tests/integration';
  rp.at = at(12 * D);
  relay.resume![0] = { ...(relay.resume![0] as Extract<NonNullable<MockThread['resume']>[0], { t: 'run' }>), command: LONG_CMD };
  // 2. A question from a one-letter agent, in a project named in Japanese, with long choices.
  const later = by(w, 't-later');
  later.shell = { ...later.shell, agentId: 'acp:q', projectId: 'p-docs', machineId: 'm-j', title: 'Send Later', attention: { ...later.shell.attention, at: at(1 * M) } };
  delete later.shell.model;
  const lp = later.pending[0] as P.QuestionPending;
  lp.text = "Benachrichtigungseinstellungen: should the scheduled message keep the sender's time zone (Europe/Berlin) or the recipient device's?";
  lp.choices = [
    { id: 'c1', title: "Keep the sender's time zone, Europe/Berlin, for every device the message is delivered to", detail: 'A message set for 09:00 arrives at 09:00 in Berlin, wherever the phone is.' },
    { id: 'c2', title: 'Device' },
  ];
  later.shell.attention.detail = lp.text;
  for (const e of later.entries) if (e.type === 'agent') e.agentId = 'acp:q';
  // 3. The review: 312 files, one of them 4,000 lines.
  const lim = by(w, 't-limits');
  lim.shell = { ...lim.shell, agentId: 'antigravity', model: 'gemini-4-neon', title: 'Monthly limits in the meter, the settings page, the server and every translation (312 files)', branch: 'release/1.0.9-hotfix-monthly-limits-for-cursor-and-opencode-accounts' };
  lim.files[0].path = 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/usage/UsageMeterWithMonthlyWindowsAndResetDates.kt';
  lim.files.unshift({ path: 'Compose/kotlin-js-store/yarn.lock', add: 3912, del: 88, generated: 4000 });
  for (let n = 0; n < 297; n++) lim.files.push({ path: `Translations/generated/${['de', 'fr', 'ja', 'ar', 'pt-BR', 'zh-Hans'][n % 6]}/Localizable-${n}.strings`, add: 9, del: 1 });
  lim.shell.change = { files: lim.files.length, add: 41284, del: 3088 };
  for (const e of lim.entries) if (e.type === 'agent') e.agentId = 'antigravity';
  // AGENTS-B.md: what each reply used, as Antigravity reports it, at its largest.
  for (const e of lim.entries) if (e.type === 'agent' && e.state !== 'working') e.spent = { input: 1_284_000, output: 96_400, cacheRead: 1_020_000 };
  // Its worktree on a long branch, a merge that conflicts and a hook that refuses the commit, with their text.
  lim.shell.worktree = { path: '/Users/aleksandra/Developer/lumen/.lumen/worktrees/release-1.0.9-hotfix-monthly-limits-for-cursor-and-opencode-accounts', branch: lim.shell.branch!, base: BRANCH };
  lim.shell.ahead = 128;
  lim.shell.pr = { number: 12345, url: 'https://github.com/example/lumen/pull/12345', state: 'draft', checks: 'failing' };
  lim.conflict = 'CONFLICT (content): Merge conflict in Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/usage/UsageMeterWithMonthlyWindowsAndResetDates.kt\nCONFLICT (modify/delete): Translations/generated/ja/Localizable-2.strings deleted in HEAD and modified in release/1.0.9-hotfix-monthly-limits-for-cursor-and-opencode-accounts.\nAutomatic merge failed; fix conflicts and then commit the result.';
  lim.hook = 'husky - pre-commit hook exited with code 1 (error)\n> lint-staged\n✖ eslint --fix:\n  /Users/aleksandra/Developer/lumen/Compose/kotlin-js-store/yarn.lock\n    1:1  error  Parsing error: Unexpected token  (no-undef)\n✖ 1 problem (1 error, 0 warnings)';
  // 4. A failure with an unbreakable path and a Japanese line.
  const ng = by(w, 't-nightly');
  const log = [
    '> Task :windowsApp:macSign',
    'Signing /Volumes/Data/Developer/Lumen/build/compose/binaries/main-release/app/Lumen.app/Contents/Runtime/Contents/Home/lib/server/libjvm.dylib',
    '> Task :windowsApp:macNotarize FAILED',
    'notarytool: エラー: キーチェーンがロックされています。build-box でサインインしてください。',
    'Killed: 9 (out of memory after 29m 58s)',
    'BUILD FAILED in 1h 04m 12s',
  ];
  ng.shell.attention = { kind: 'failure', at: at(22 * M), detail: 'エラー: キーチェーンがロックされています', exitCode: 137 };
  const ne = ng.entries[1] as P.AgentEntry;
  ne.failure = { message: 'エラー: キーチェーンがロックされています', exitCode: 137, log };
  const fs = ne.steps[2];
  fs.command = 'xcrun notarytool submit build/macos/Lumen-1.0.9-202611190221-arm64-notarized-stapled.dmg --keychain-profile lumen-notary --wait --timeout 30m';
  fs.exitCode = 137;
  fs.output = log;
  // 5. A working thread with an emoji-first agent, a CJK title, no model and a 2,000-character message.
  const paged = by(w, 't-paged');
  paged.shell = { ...paged.shell, agentId: 'acp:fox', projectId: 'p-x', title: 'ページングされたスレッド一覧: 900 件で止まる問題を直す', attention: { ...paged.shell.attention, startedAt: at(1284 * H) } };
  delete paged.shell.model;
  delete paged.shell.effort;
  for (const e of paged.entries) if (e.type === 'agent') e.agentId = 'acp:fox';
  (paged.entries[0] as P.UserEntry).text =
    'The thread list loads every thread at once and stalls on 900. ' +
    'Here is the trace from https://example.com/workspaces/lumen/projects/paged-list/traces/9f8e7d6c-5b4a-4c3d-8e2f-1a0b9c8d7e6f?tab=frames&filter=long-tasks&from=2026-11-19T06:21:00Z. '.repeat(3) +
    'Page it: 60 at a time, the next page when the end is 10 rows away, and keep the scroll where it is. ' +
    'Every row is 58 px; on the Fold it is 64. '.repeat(30);
  // 6. Lumi with no machine at all, and an Arabic title.
  const lumi = by(w, 't-lumi');
  lumi.shell = { ...lumi.shell, title: 'إصلاح قائمة المحادثات على الهاتف', machineId: 'm-gone' };
  delete lumi.shell.attention.detail;
  // 7. A finished thread with no title and no project.
  const undo = by(w, 't-undo');
  undo.shell.title = '';
  delete undo.shell.projectId;
  undo.shell.attention = { kind: 'finished', at: undo.shell.attention.at, detail: 'Finished.' };
  // 8. The usage meter at its edges, and limits that could not be read.
  w.usage = [
    // 65 at its worst: a limit used up, a window no longer than a minute from its reset, a model's own week, a week
    // read long ago, and figures past 100 and under 0 as an engine might round them.
    { agentId: 'claude', readable: true, windows: [{ name: '5h', usedPct: 100 }, { name: 'week', usedPct: 100.4, resetsAt: now + 40_000 }, { name: 'week', usedPct: 99.6, model: 'sonnet' }], readAt: now - 9 * 86_400_000 },
    { agentId: 'codex', readable: true, windows: [{ name: '5h', usedPct: 0 }, { name: 'week', usedPct: -0.4 }, { name: 'month', usedPct: 50 }] },
    { agentId: 'cursor', readable: false, windows: [] },
    { agentId: 'antigravity', readable: true, windows: [{ name: 'week', usedPct: 93 }] },
  ];
  // 9. 118 more requests and questions, so the counts pass 99.
  for (let n = 0; n < 118; n++) {
    const req = n % 2 === 0;
    const id = `t-w${n}`;
    const title = n === 0 ? 'Rename <ThreadRow> & <ThreadList> to "Row" and "List"' : (req ? 'Run the migration on shard ' : 'Which name for shard ') + (n + 2);
    const pdId = `p-w${n}`;
    const t = at((n + 2) * M);
    const pending: P.Pending = req
      ? { type: 'request', id: pdId, threadId: id, at: t, tool: 'run', command: `./migrate.sh --shard ${n + 2}`, cwd: '~/Developer/lumen', scopes: ['once', 'thread', 'project'] }
      : { type: 'question', id: pdId, threadId: id, at: t, text: 'Which name should the shard use?', choices: [{ id: 'c1', title: `shard-${n + 2}` }, { id: 'c2', title: `s${n + 2}` }], allowText: true };
    w.threads.push({
      shell: blankShell(id, { agentId: req ? 'codex' : 'acp:q', machineId: w.machineId, projectId: 'p-relay', title, run: 'waiting', unread: n % 3 === 0, attention: { kind: pending.type, at: t, pendingId: pdId, detail: req ? (pending as P.RequestPending).command : (pending as P.QuestionPending).text, ...(req ? { tool: (pending as P.RequestPending).tool } : {}) }, updatedAt: t }, t - M),
      entries: [
        { type: 'user', id: `u-${id}`, at: t - M, text: title },
        { type: 'agent', id: `a-${id}`, at: t - M, agentId: req ? 'codex' : 'acp:q', state: 'working', text: '', steps: [] },
      ],
      pending: [pending],
      queue: [],
      files: [],
      allowed: new Set(),
      resume: req ? [{ t: 'run', command: (pending as P.RequestPending).command!, lines: ['migrated'] }] : [{ t: 'ask', text: (pending as P.QuestionPending).text, choices: [] }],
    });
  }
  // Devices with everything long: names, many of them, one in Arabic, one never seen since pairing.
  w.remote = {
    enabled: true,
    port: 47611,
    addresses: ['192.168.178.200:47611', '10.211.55.2:47611', '172.16.254.254:47611', `${'aleksandras-macbook-pro-m5-max-128-gb'}.local:47611`],
    devices: [
      { id: 'd-w1', name: "Aleksandra's Galaxy Z Fold 7 with the long name it gave itself at setup", os: 'android', pairedAt: at(400 * D), lastSeenAt: at(3 * M), online: true },
      { id: 'd-w2', name: 'هاتف ليلى', os: 'android', pairedAt: at(30 * D), lastSeenAt: at(9 * D), online: false },
      { id: 'd-w3', name: 'J', os: 'android', pairedAt: at(2 * H), online: false },
      ...Array.from({ length: 9 }, (_, n) => ({ id: `d-w${n + 4}`, name: `Test phone ${n + 1}`, os: 'android' as const, pairedAt: at((n + 2) * D), lastSeenAt: at((n + 1) * H), online: n % 3 === 0 })),
    ],
  };
  return w;
}

function empty(now: number): World {
  const w = demo(now);
  w.threads = [];
  w.remote = { enabled: false, addresses: [], devices: [] };
  w.projects.forEach((p) => (p.working = 0));
  return w;
}

/** The first open on a computer: no project, no thread, Claude Code found but not signed in, Codex not found, the
 *  Demo agent, no device, no limits read. */
function fresh(now: number): World {
  const w = demo(now);
  const NOT = { plan: 'asks', acceptEdits: 'asks', auto: 'reviewed', fullAccess: 'unasked' } as const;
  w.threads = [];
  w.projects = [];
  w.machines = w.machines.filter((m) => m.self);
  w.agents = [
    agent('claude', 'Claude Code', 'CC', ['Opus', 'Sonnet', 'Haiku'], { version: '2.1.40', problem: 'not-signed-in', signIn: 'claude /login', efforts: ['low', 'medium', 'high', 'max'], access: NOT }),
    { id: 'codex', name: 'Codex', mark: 'CX', installed: false, models: [], access: NOT, can: [] },
    agent('fake', 'Demo agent', 'DA', ['Fast', 'Thorough'], { version: '0.1.0', efforts: ['low', 'medium', 'high'], access: NOT }),
  ];
  delete w.agents[0].defaultModel;
  w.usage = w.agents.map((a) => ({ agentId: a.id, readable: false, windows: [] }));
  w.remote = { enabled: false, addresses: [], devices: [] };
  return w;
}

function one(now: number): World {
  const w = demo(now);
  w.threads = w.threads.filter((t) => t.shell.id === 't-relay' || t.shell.id === 't-help');
  w.usage = w.usage.slice(0, 1);
  w.machines = w.machines.slice(0, 1);
  w.remote.devices = w.remote.devices.slice(1);
  w.projects = w.projects.filter((p) => p.id === 'p-relay' || p.id === 'p-site').map((p) => ({ ...p, working: 0 }));
  return w;
}

/** 1,000 threads and one thread with 5,000 entries, for the performance checks. */
function big(now: number): World {
  const w = demo(now);
  const at = (ago: number) => now - ago;
  const kinds: P.AttentionKind[] = ['request', 'question', 'failure', 'review', 'finished', 'none', 'none', 'finished'];
  const agents = ['claude', 'codex', 'opencode', 'cursor', 'muse'];
  const projects = w.projects.map((p) => p.id);
  const base = w.threads.length;
  for (let n = 0; n < 1000 - base - 1; n++) {
    const id = `t-b${n}`;
    const kind = kinds[n % kinds.length];
    const agentId = agents[n % agents.length];
    const t = at((n + 1) * 7 * M);
    const pending: P.Pending[] =
      kind === 'request'
        ? [{ type: 'request', id: `p-b${n}`, threadId: id, at: t, tool: 'run', command: `npm run check -- --shard ${n}`, scopes: ['once', 'thread', 'project'] }]
        : kind === 'question'
          ? [{ type: 'question', id: `p-b${n}`, threadId: id, at: t, text: `Should shard ${n} keep its old name?`, choices: [{ id: 'c1', title: 'Keep it' }, { id: 'c2', title: 'Rename it' }], allowText: true }]
          : [];
    const attention: P.Attention =
      kind === 'request' || kind === 'question'
        ? { kind, at: t, pendingId: pending[0].id, detail: kind === 'request' ? (pending[0] as P.RequestPending).command : (pending[0] as P.QuestionPending).text, ...(kind === 'request' ? { tool: 'run' as const } : {}) }
        : kind === 'failure'
          ? { kind, at: t, detail: 'Error: 3 tests failed', exitCode: 1 }
          : kind === 'finished'
            ? { kind, at: t, detail: `Finished shard ${n}.` }
            : { kind, at: t };
    w.threads.push({
      shell: blankShell(
        id,
        {
          agentId,
          machineId: w.machineId,
          projectId: projects[n % projects.length],
          title: `Thread ${n + 1}: tidy the ${['store', 'list', 'relay', 'site', 'meter'][n % 5]} code`,
          run: kind === 'request' || kind === 'question' ? 'waiting' : kind === 'failure' ? 'failed' : 'idle',
          unread: n % 4 === 0,
          done: n % 13 === 0,
          attention,
          ...(kind === 'review' ? { change: { files: 3, add: 40 + (n % 50), del: n % 20 } } : {}),
          updatedAt: t,
        },
        t - M,
      ),
      entries: [
        { type: 'user', id: `u-${id}`, at: t - M, text: `Tidy shard ${n}.` },
        { type: 'agent', id: `a-${id}`, at: t - M, agentId, state: kind === 'failure' ? 'failed' : kind === 'request' || kind === 'question' ? 'working' : 'done', text: `Looked at shard ${n}.`, steps: [], ...(kind === 'failure' ? { failure: { message: 'Error: 3 tests failed', exitCode: 1, log: ['FAIL tests/a.test.ts', 'Error: 3 tests failed'] } } : {}) },
      ],
      pending,
      queue: [],
      files: kind === 'review' ? [{ path: 'src/a.ts', add: 20, del: 4 }, { path: 'src/b.ts', add: 12, del: 3 }, { path: 'src/c.ts', add: 8, del: 0 }] : [],
      allowed: new Set(),
    });
  }
  // The long thread: 5,000 entries.
  const entries: P.Entry[] = [];
  for (let n = 0; n < 5000; n++) {
    const t = at((5000 - n) * M);
    if (n % 2 === 0) entries.push({ type: 'user', id: `u-long-${n}`, at: t, text: `Message ${n / 2 + 1}: check the ${['list', 'store', 'relay'][n % 3]} again and tell me what changed.` });
    else
      entries.push({
        type: 'agent',
        id: `a-long-${n}`,
        at: t,
        agentId: 'claude',
        state: 'done',
        workedMs: 4000 + (n % 50) * 1000,
        text: `Reply ${(n + 1) / 2}. I read **${n % 7} files** and changed \`src/file${n % 11}.ts\`.\n\n- The list keeps its place.\n- The store pages at 60.\n\nNothing else changed.`,
        steps: [
          { id: `s-long-${n}-1`, kind: 'read', state: 'ok', startedAt: t, ms: 300, path: `src/file${n % 11}.ts` },
          { id: `s-long-${n}-2`, kind: 'edit', state: 'ok', startedAt: t, ms: 900, path: `src/file${n % 11}.ts`, add: 3, del: 1 },
        ],
      });
  }
  w.threads.push({
    shell: blankShell('t-long', { agentId: 'claude', machineId: w.machineId, projectId: 'p-lumen', title: 'A thread with 5,000 entries', unread: true, attention: { kind: 'finished', at: at(1 * M), detail: 'Nothing else changed.' }, updatedAt: at(1 * M) }, at(5001 * M)),
    entries,
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  });
  return w;
}
