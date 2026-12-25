// The prototype's sample content (docs/prototype/src/data.js), as the protocol's objects.
import type * as P from '../../protocol/types';
import { agent, blankShell, type Act, type MockThread, type ReviewFileSpec, type World } from './world';

const M = 60_000,
  H = 60 * M,
  D = 24 * H;

const ALL: P.AgentAbility[] = ['steer', 'images', 'files', 'fork', 'effort', 'plan', 'commands', 'tools'];
// AGENTS-B.md: Muse and Antigravity as the engine lists them (crates/lumen-engine/src/agents/muse.rs, antigravity.rs).
const MUSE_ACCESS: P.Agent['access'] = { plan: 'asks', acceptEdits: 'asks', auto: 'reviewed', fullAccess: 'unasked' };
const MUSE_NOTES: P.AccessNotes = {
  acceptEdits: "Muse can't ask you while it works here, so at this level it runs no commands at all: it reads, edits files and answers.",
  auto: "Muse's own judge decides what it may run; nobody can be asked here, so what the judge refuses is refused.",
};
const AGY_ACCESS: P.Agent['access'] = { plan: 'asks', acceptEdits: 'unknown', auto: 'unknown', fullAccess: 'unasked' };
const AGY_NOTES: P.AccessNotes = {
  acceptEdits: "Antigravity runs here with nobody to answer it: whether a command it would ask about is refused or run, Lumen can't tell.",
  auto: "Antigravity's auto mode runs here with nobody to answer it: whether what it would ask about is refused or run, Lumen can't tell.",
};
export const AGENTS = (): P.Agent[] => [
  // r12-settings: each plan as its program reports it (AGENTSETUP.md, "Each agent's plan"); Cursor, not signed in, says none.
  agent('claude', 'Claude Code', 'CC', ['Opus 5.5', 'Sonnet 5.5', 'Fable 5.2'], { efforts: ['low', 'medium', 'high'], can: ALL, plan: 'Claude Max' }),
  agent('codex', 'Codex', 'CX', ['GPT-5.6 Sol', 'GPT-5.6 Mini'], { efforts: ['low', 'medium', 'high'], can: ['images', 'files', 'fork', 'effort', 'commands', 'tools'], plan: 'ChatGPT Plus' }),
  // AGENTS-A.md: OpenCode's models name their provider and carry their own effort levels (its variants); Cursor and
  // OpenCode each run commands unasked below Full access at one level.
  agent('opencode', 'OpenCode', 'OC', [], {
    version: '2.2.6',
    models: [
      // r11-more (opencode-models.png): how each is paid for, as the engine reads it from its provider and price.
      { id: 'opencode-go/kimi-k3', name: 'Kimi K3', provider: 'OpenCode Go', efforts: ['low', 'medium', 'high'], paid: 'plan' },
      { id: 'anthropic/claude-opus-5-5', name: 'Claude Opus 5.5', provider: 'Anthropic', efforts: ['high', 'max'], paid: 'api' },
      { id: 'openai/gpt-6-sol', name: 'GPT-6 Sol', provider: 'OpenAI', efforts: [], paid: 'api' },
      { id: 'zai-coding-plan/glm-5.4', name: 'GLM-5.4', provider: 'Z.AI Coding Plan', paid: 'plan' },
      { id: 'opencode-go/hungerg-free', name: 'HungerG Free', provider: 'OpenCode Go', paid: 'plan' },
      { id: 'openrouter/solar-mini-4.5', name: 'Solar Mini 4.5 (Preview)', provider: 'OpenRouter', paid: 'api' },
      { id: 'openrouter/daisyrose-27b', name: 'DaisyRose 27B', provider: 'OpenRouter', paid: 'api' },
      { id: 'opencode/seaglass-alpha-free', name: 'Seaglass Alpha Free', provider: 'OpenCode', paid: 'free' },
      { id: 'opencode/tidepool-alpha-free', name: 'Tidepool Alpha Free', provider: 'OpenCode', paid: 'free' },
    ],
    defaultModel: 'opencode-go/kimi-k3',
    access: { plan: 'asks', acceptEdits: 'asks', auto: 'unasked', fullAccess: 'unasked' },
    // r17-agents: pictures as file parts of its prompt (agents/opencode.rs).
    can: ['images', 'files', 'fork', 'effort', 'plan', 'tools'],
    plan: 'OpenCode Go, OpenRouter',
  }),
  agent('cursor', 'Cursor', 'CU', ['Composer 2'], { problem: 'not-signed-in', signIn: 'cursor-agent login', access: { plan: 'asks', acceptEdits: 'unasked', auto: 'reviewed', fullAccess: 'unasked' }, can: ['files', 'plan', 'tools'] }),
  agent('muse', 'Muse', 'MU', ['Muse 2', 'Muse Spark 1.3'], { efforts: ['low', 'medium', 'high'], can: ['files', 'effort', 'tools'], access: MUSE_ACCESS, accessNotes: MUSE_NOTES, plan: 'Meta account' }),
  agent('acp:lumi', 'Lumi', 'LM', [], { access: { plan: 'asks', acceptEdits: 'asks', auto: 'asks', fullAccess: 'asks' }, bot: true }),
  agent('antigravity', 'Antigravity', 'AG', ['Gemini 4 Neon'], { installed: false, can: ['files', 'effort'], access: AGY_ACCESS, accessNotes: AGY_NOTES }),
];

const d = (kind: P.DiffLine['kind'], old: number | '', nw: number | '', text: string): P.DiffLine => ({
  kind,
  ...(old !== '' ? { old } : {}),
  ...(nw !== '' ? { new: nw } : {}),
  text,
});

export const LIMITS_FILES = (): ReviewFileSpec[] => [
  {
    path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/usage/UsageMeter.kt',
    add: 42,
    del: 8,
    lines: [
      d('hunk', '', '', '@@ -58,12 +58,24 @@ fun UsageMeter(window: LimitWindow)'),
      d('context', 58, 58, '    val left = window.left(now)'),
      d('del', 59, '', '    Bar(fraction = left, label = "${window.name} left")'),
      d('add', '', 59, '    Bar(fraction = left, label = window.label(LeftOrUsed.current))'),
      d('add', '', 60, '    if (window.kind == LimitKind.Monthly) {'),
      d('add', '', 61, '      Text(window.resetsOn.monthDay(), style = Meta)'),
      d('add', '', 62, '    }'),
      d('context', 60, 63, '    Spacer(Modifier.height(4.dp))'),
    ],
  },
  {
    path: 'Server/lumen-server.py',
    add: 31,
    del: 4,
    viewed: true,
    lines: [
      d('hunk', '', '', '@@ -31840,7 +31840,10 @@ class Limits:'),
      d('context', 31842, 31842, '    def windows(self, agent):'),
      d('del', 31843, '', '        return [self.five_hour(agent), self.weekly(agent)]'),
      d('add', '', 31843, '        found = [self.five_hour(agent), self.weekly(agent)]'),
      d('add', '', 31844, '        if (month := self.monthly(agent)) is not None:'),
      d('add', '', 31845, '            found.append(month)'),
      d('add', '', 31846, '        return found'),
    ],
  },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/Limits.kt', add: 28, del: 2 },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/UsageStore.kt', add: 19, del: 6 },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/usage/LeftOrUsed.kt', add: 12, del: 3, status: 'added' },
  { path: 'Server/test_limits.py', add: 44, del: 0, status: 'added' },
  { path: 'Translations/Localizable.xcstrings', add: 9, del: 0 },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/usage/UsageRow.kt', add: 7, del: 5 },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/LimitWindow.kt', add: 6, del: 2 },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/settings/UsagePage.kt', add: 5, del: 3 },
  { path: 'Server/testdata/limits.json', add: 4, del: 0, status: 'added' },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/CursorLimits.kt', add: 3, del: 1 },
  { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/OpenCodeLimits.kt', add: 3, del: 1 },
  { path: 'Docs/usage.md', add: 1, del: 0 },
];

const RELAY_TEST_LINES = [
  'test_backoff_caps_at_thirty_seconds (test_lumen_relay.RetryTests) ... ok',
  'test_backoff_doubles_with_full_jitter (test_lumen_relay.RetryTests) ... ok',
  'test_backoff_resets_after_a_good_connection (test_lumen_relay.RetryTests) ... ok',
  'test_gives_up_never (test_lumen_relay.RetryTests) ... ok',
  'test_jitter_stays_under_the_cap (test_lumen_relay.RetryTests) ... ok',
  'test_first_retry_waits_one_second (test_lumen_relay.RetryTests) ... ok',
  '',
  'Ran 348 tests in 41.2s',
  '',
  'OK',
];

export function demo(now = Date.now()): World {
  const at = (ago: number) => now - ago;
  const machineId = 'm-macmini';
  const machines: P.Machine[] = [
    { id: machineId, name: 'Mac mini', os: 'mac', online: true, self: true },
    { id: 'm-buildbox', name: 'build-box', os: 'linux', online: true, self: false },
    { id: 'm-workpc', name: 'workpc', os: 'windows', online: false, self: false },
  ];
  const projects: P.Project[] = [
    // PROJECTS.md: her scripts (the Run key, a worktree's setup).
    { id: 'p-lumen', name: 'lumen', path: '/Users/dev/Developer/lumen', machineId, color: '#2f9e8f', order: 1, isGit: true, branch: 'audit-fixes', working: 1, scripts: [{ name: 'Setup', command: 'npm ci', setup: true }, { name: 'Dev server', command: 'npm run dev -- --port $PORT' }, { name: 'Tests', command: 'npm test -- --run' }] },
    { id: 'p-relay', name: 'relay', path: '/Users/dev/Developer/lumen/Relay', machineId, color: '#d08a2b', order: 2, isGit: true, branch: 'relay/retry-backoff', working: 0, icon: { v: 'r1', from: 'found', name: 'docs/icon.svg' } },
    { id: 'p-site', name: 'lumen-site', path: '/Users/dev/Developer/lumen-site', machineId, color: '#4f7fd6', order: 3, isGit: true, branch: 'main', working: 0, icon: { v: 's1', from: 'found', name: 'public/favicon.svg' } },
  ];
  // 65: three windows for Claude Code (its tightest the week for Opus), two for Codex, a month for Cursor, OpenCode
  // with no limit, and Muse before its first run. (The real engine marks every ACP agent as reporting no limit; the
  // demo shows each case once.)
  const next = (weekday: number, hour: number) => {
    const d = new Date(now);
    d.setHours(hour, 0, 0, 0);
    let add = (weekday - d.getDay() + 7) % 7;
    if (add === 0 && d.getTime() <= now) add = 7;
    d.setDate(d.getDate() + add);
    return d.getTime();
  };
  const thursday = next(4, 9);
  const monthEnd = new Date(new Date(now).getFullYear(), new Date(now).getMonth() + 1, 1).getTime();
  const usage: P.Usage[] = [
    {
      agentId: 'claude',
      readable: true,
      windows: [
        { name: '5h', usedPct: 38, resetsAt: at(-2 * H) },
        { name: 'week', usedPct: 66, resetsAt: thursday },
        { name: 'week', usedPct: 82, resetsAt: thursday, model: 'opus' },
      ],
      readAt: at(2 * M),
    },
    { agentId: 'codex', readable: true, windows: [{ name: '5h', usedPct: 19, resetsAt: at(-3 * H) }, { name: 'week', usedPct: 9, resetsAt: next(1, 2) }], readAt: at(2 * M) },
    { agentId: 'cursor', readable: true, windows: [{ name: 'month', usedPct: 54, resetsAt: monthEnd }], readAt: at(3 * H) },
    { agentId: 'opencode', readable: false, windows: [], noLimits: true },
    { agentId: 'muse', readable: false, windows: [] },
  ];

  const threads: MockThread[] = [];
  const add = (t: Omit<MockThread, 'allowed' | 'queue' | 'pending' | 'files'> & Partial<MockThread>) =>
    threads.push({ allowed: new Set(), queue: [], pending: [], files: [], ...t });

  // 1. A request: Codex wants to run the relay tests.
  {
    const id = 't-relay';
    const pd: P.RequestPending = {
      type: 'request',
      id: 'pr-relay',
      threadId: id,
      at: at(6 * M),
      tool: 'run',
      command: 'python3 -m unittest test_lumen_relay',
      cwd: '~/Developer/lumen/Relay',
      reason: "To check it I want to run the relay's own tests. They start a local relay on port 0 and never reach the live one.",
      scopes: ['once', 'thread', 'project'],
    };
    add({
      shell: blankShell(
        id,
        {
          agentId: 'codex',
          model: 'gpt-5-6-sol',
          machineId,
          projectId: 'p-relay',
          title: 'Fix relay retry backoff',
          branch: 'relay/retry-backoff',
          access: 'acceptEdits',
          run: 'waiting',
          unread: true,
          attention: { kind: 'request', at: at(6 * M), pendingId: pd.id, detail: pd.command, tool: pd.tool },
          change: { files: 2, add: 46, del: 9 },
          updatedAt: at(6 * M),
        },
        at(9 * M),
      ),
      entries: [
        { type: 'user', id: 'u-relay-1', at: at(9 * M), text: 'The relay retries every second forever when the server is down. Back off with jitter, cap it at 30 s, and test it.' },
        {
          type: 'agent',
          id: 'a-relay-1',
          at: at(9 * M),
          agentId: 'codex',
          model: 'gpt-5-6-sol',
          state: 'working',
          text: 'Backoff now doubles from 1 s with full jitter and stops growing at 30 s. Six new RetryTests cover the cap and the reset after a good connection.',
          steps: [
            { id: 's-r1', kind: 'read', state: 'ok', startedAt: at(9 * M), ms: 400, path: 'Relay/lumen_relay.py', detail: '2 files, 1,912 lines' },
            { id: 's-r2', kind: 'edit', state: 'ok', startedAt: at(8 * M), ms: 1800, path: 'Relay/lumen_relay.py', add: 31, del: 9, detail: 'backoff with jitter, capped at 30 s' },
            { id: 's-r3', kind: 'write', state: 'ok', startedAt: at(7 * M), ms: 1100, path: 'Relay/test_lumen_relay.py', add: 15, detail: 'six RetryTests' },
          ],
        },
      ],
      pending: [pd],
      files: [
        { path: 'Relay/lumen_relay.py', add: 31, del: 9 },
        { path: 'Relay/test_lumen_relay.py', add: 15, del: 0, status: 'added' },
      ],
      resume: [
        { t: 'run', command: pd.command!, cwd: pd.cwd, lines: RELAY_TEST_LINES, denied: [{ t: 'say', text: '\n\nYou said no, so I did not run the tests. I am looking for another way to check the change.' }, { t: 'think', ms: 1200 }, { t: 'say', text: ' I read the change again line by line instead. It is ready for you to check.' }] },
        { t: 'say', text: '\n\nAll 348 relay tests pass, the six new ones with them. It is ready for your review.' },
        { t: 'change', files: [{ path: 'Relay/lumen_relay.py', add: 31, del: 9 }, { path: 'Relay/test_lumen_relay.py', add: 15, del: 0, status: 'added' }] },
      ],
    });
  }

  // 2. A question from Muse.
  {
    const id = 't-later';
    const pd: P.QuestionPending = {
      type: 'question',
      id: 'pq-later',
      threadId: id,
      at: at(9 * M),
      text: 'On the phone, should Send Later keep its own clock key beside Send, or move into the menu you get by holding Send?',
      choices: [
        { id: 'c1', title: 'Keep the clock key', detail: 'One tap to schedule. It takes 44 px beside Send.' },
        { id: 'c2', title: 'Move it into the send menu', detail: 'Hold Send, then Send Later. The composer stays as it is.' },
      ],
      allowText: true,
    };
    const build: Act[] = [
      { t: 'read', path: 'composer/SendRow.kt', ms: 500 },
      { t: 'say', text: 'Building it the way you chose. ' },
      { t: 'edit', path: 'composer/SendRow.kt', add: 22, del: 4, ms: 1400 },
      { t: 'say', text: 'It is in, and it matches the Mac.' },
      { t: 'change', files: [{ path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/composer/SendRow.kt', add: 22, del: 4 }] },
    ];
    add({
      shell: blankShell(
        id,
        {
          agentId: 'muse',
          model: 'muse-2',
          machineId,
          projectId: 'p-lumen',
          title: 'Send Later on the phone',
          branch: 'send-later-phone',
          run: 'waiting',
          unread: true,
          attention: { kind: 'question', at: at(9 * M), pendingId: pd.id, detail: pd.text },
          updatedAt: at(9 * M),
        },
        at(12 * M),
      ),
      entries: [
        { type: 'user', id: 'u-later-1', at: at(12 * M), text: 'Add Send Later to the phone composer, the same as on the Mac.' },
        {
          type: 'agent',
          id: 'a-later-1',
          at: at(12 * M),
          agentId: 'muse',
          model: 'muse-2',
          state: 'working',
          text: 'The Mac puts Send Later in the send menu. On the phone there are two ways to do it, and I want your call before I build one. Either works. The clock key is faster, the menu keeps the field wider on small phones.',
          steps: [
            { id: 's-l1', kind: 'read', state: 'ok', startedAt: at(11 * M), ms: 300, path: 'composer/SendRow.kt' },
            { id: 's-l2', kind: 'tool', state: 'ok', startedAt: at(10 * M), ms: 12000, title: 'Preview', detail: 'Drew both on a 360 px phone. The clock key leaves the field 212 px wide.' },
          ],
        },
      ],
      pending: [pd],
      resume: [{ t: 'ask', text: pd.text, choices: pd.choices, then: { 0: build, 1: build, [-1]: build } }],
    });
  }

  // 3. A review from OpenCode.
  add({
    shell: blankShell(
      't-limits',
      {
        agentId: 'opencode',
        model: 'opencode-go/kimi-k3',
        machineId,
        projectId: 'p-lumen',
        title: 'Monthly limits in the meter',
        branch: 'monthly-limits',
        unread: true,
        attention: { kind: 'review', at: at(12 * M) },
        change: { files: 14, add: 214, del: 36 },
        worktree: { path: '/Users/dev/Developer/lumen/.lumen/worktrees/t-limits', branch: 'lumen/monthly-limits', base: 'audit-fixes', port: 4100 },
        ahead: 2,
        updatedAt: at(12 * M),
      },
      at(20 * M),
    ),
    entries: [
      { type: 'user', id: 'u-lim-1', at: at(20 * M), checkpoint: 'cp-lim-1', text: 'Cursor and OpenCode have monthly limits. Show them in the meter with the others, and when they reset.' },
      {
        type: 'agent',
        id: 'a-lim-1',
        at: at(19 * M),
        agentId: 'opencode',
        model: 'opencode-go/kimi-k3',
        state: 'done',
        workedMs: 6 * M + 41_000,
        text: 'Monthly windows now show in the usage meter beside the 5-hour and weekly ones. The server reads them for Cursor and OpenCode, the meter says when each one resets, and **Left / Used** switches all three at once.\n\nTests pass:\n\n- Engine tests: 2,049 passed\n- Desktop tests: 2,157 passed\n- Translations: 9 new strings, all filled\n\nIt is ready for your review.',
        steps: [
          ...Array.from({ length: 22 }, (_, i): P.Step => ({ id: `s-lim-r${i}`, kind: 'read', state: 'ok', startedAt: at(19 * M - i * 1000), ms: 300, path: `Compose/shared/src/file${i}.kt` })),
          ...LIMITS_FILES().map((f, i): P.Step => ({ id: `s-lim-e${i}`, kind: 'edit', state: 'ok', startedAt: at(16 * M - i * 1000), ms: 900, path: f.path, add: f.add, ...(f.del ? { del: f.del } : {}) })),
          { id: 's-lim-t', kind: 'run', state: 'ok', startedAt: at(13 * M), ms: 64_000, command: './gradlew :shared:desktopTest', exitCode: 0, output: ['BUILD SUCCESSFUL in 1m 4s'] },
        ],
      },
    ],
    files: LIMITS_FILES(),
  });

  // 4. A failure: the nightly build could not notarize.
  {
    const log = [
      '> Task :windowsApp:macSign',
      'Signing Lumen.app with Developer ID Application',
      '> Task :windowsApp:macNotarize FAILED',
      'notarytool: error: The keychain is locked.',
      'Unlock it on build-box, or sign in to the notary again.',
      'BUILD FAILED in 4m 12s',
    ];
    add({
      shell: blankShell(
        't-nightly',
        {
          agentId: 'codex',
          model: 'gpt-5-6-sol',
          machineId: 'm-buildbox',
          projectId: 'p-lumen',
          title: 'Nightly build: retry the signer',
          branch: 'nightly',
          access: 'auto',
          run: 'failed',
          unread: true,
          attention: { kind: 'failure', at: at(22 * M), detail: 'notarytool: error: The keychain is locked.', exitCode: 1 },
          updatedAt: at(22 * M),
        },
        at(27 * M),
      ),
      entries: [
        { type: 'user', id: 'u-n-1', at: at(27 * M), text: 'Every night at 03:00, build the Mac app and notarize it.' },
        {
          type: 'agent',
          id: 'a-n-1',
          at: at(27 * M),
          agentId: 'codex',
          state: 'failed',
          workedMs: 4 * M + 12_000,
          text: 'build-box restarted at 02:51 and nobody has signed in since, so its Keychain is still locked. The build and the signing passed. Only the upload to Apple failed.',
          steps: [
            { id: 's-n1', kind: 'run', state: 'ok', startedAt: at(27 * M), ms: 220_000, command: './gradlew :windowsApp:packageDmg', exitCode: 0, detail: 'Built Lumen 1.0.9 for Mac' },
            { id: 's-n2', kind: 'run', state: 'ok', startedAt: at(23 * M), ms: 18_000, command: './gradlew :windowsApp:macSign', exitCode: 0, detail: 'Signed it' },
            { id: 's-n3', kind: 'run', state: 'failed', startedAt: at(22 * M), ms: 2000, command: './gradlew :windowsApp:macNotarize', exitCode: 1, output: log },
          ],
          failure: { message: 'notarytool: error: The keychain is locked.', exitCode: 1, log },
        },
      ],
      resume: [
        { t: 'run', command: './gradlew :windowsApp:macNotarize', lines: ['> Task :windowsApp:macNotarize', 'Submitting Lumen-1.0.9.dmg to the notary service', 'Waiting for Apple', 'status: Accepted', 'Stapled the ticket to Lumen-1.0.9.dmg', 'BUILD SUCCESSFUL in 3m 02s'], every: 600 },
        { t: 'say', text: '\n\nNotarized on the second try. The Keychain was unlocked this time.' },
      ],
    });
  }

  // 5. A thread at work: Claude Code runs PagedListTest.
  add({
    shell: blankShell(
      't-paged',
      {
        agentId: 'claude',
        model: 'opus-5-5',
        effort: 'high',
        machineId,
        projectId: 'p-lumen',
        title: 'Paged thread list',
        branch: 'paged-thread-list',
        run: 'working',
        attention: { kind: 'working', at: at(3 * M), startedAt: at(41_000), detail: './gradlew :shared:desktopTest --tests PagedListTest', step: 'run' },
        change: { files: 3, add: 88, del: 20 },
        // Round 9: the composer's context gauge (no engine sends it yet; PROTOCOL-2.md).
        context: { used: 82_000, size: 200_000 },
        updatedAt: at(3 * M),
      },
      at(6 * M),
    ),
    entries: [
      { type: 'user', id: 'u-p-1', at: at(6 * M), text: 'The thread list loads every thread at once and stalls on 900. Page it: 60 at a time, the next page when the end is 10 rows away, and keep the scroll where it is.' },
      {
        type: 'agent',
        id: 'a-p-1',
        at: at(6 * M),
        agentId: 'claude',
        model: 'opus-5-5',
        state: 'working',
        text: 'The list now asks the store for pages of 60. Rows past the end are placeholders of the same height, so the scroll bar is honest and nothing jumps when a page lands.',
        steps: [
          { id: 's-p0', kind: 'agent', state: 'ok', startedAt: at(6 * M), ms: 41_000, title: 'Explore', detail: 'Find where the thread list loads its rows' },
          { id: 's-p0a', kind: 'search', state: 'ok', startedAt: at(6 * M), ms: 900, detail: 'loadThreads', parent: 's-p0' },
          { id: 's-p0b', kind: 'read', state: 'ok', startedAt: at(6 * M), ms: 400, path: 'ThreadRepository.kt', parent: 's-p0' },
          { id: 's-p1', kind: 'read', state: 'ok', startedAt: at(6 * M), ms: 600, path: 'ThreadList.kt' },
          { id: 's-p2', kind: 'read', state: 'ok', startedAt: at(6 * M), ms: 300, path: 'ThreadStore.kt' },
          { id: 's-p3', kind: 'edit', state: 'ok', startedAt: at(5 * M), ms: 2100, path: 'ThreadStore.kt', add: 29, del: 3 },
          { id: 's-p4', kind: 'edit', state: 'ok', startedAt: at(4 * M), ms: 3400, path: 'ThreadList.kt', add: 41, del: 17 },
          { id: 's-p5', kind: 'write', state: 'ok', startedAt: at(4 * M), ms: 1200, path: 'PagedListTest.kt', add: 18 },
          {
            id: 's-p6',
            kind: 'run',
            state: 'running',
            startedAt: at(41_000),
            command: './gradlew :shared:desktopTest --tests PagedListTest',
            output: ['> Task :shared:desktopTest', 'PagedListTest > keepsScrollWhenPageArrives PASSED', 'PagedListTest > loadsNextPageAtTheEnd PASSED'],
          },
        ],
        plan: [
          { text: 'Page the store: `ThreadStore.page(from, 60)`', state: 'done' },
          { text: 'Placeholder rows at the real height', state: 'done' },
          { text: 'Load the next page 10 rows before the end', state: 'done' },
          { text: 'Run PagedListTest', state: 'doing' },
          { text: 'Check scroll on the phone build', state: 'todo' },
        ],
      },
    ],
    files: [
      { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/ThreadStore.kt', add: 29, del: 3 },
      { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/ThreadList.kt', add: 41, del: 17 },
      { path: 'Compose/shared/src/desktopTest/kotlin/PagedListTest.kt', add: 18, del: 0, status: 'added' },
    ],
    resume: [
      { t: 'run', stepId: 's-p6', command: './gradlew :shared:desktopTest --tests PagedListTest', lines: ['PagedListTest > dropsAPageItNoLongerShows PASSED', '', 'BUILD SUCCESSFUL in 52s'], every: 2400 },
      { t: 'planState', index: 3, state: 'done' },
      { t: 'planState', index: 4, state: 'doing' },
      { t: 'say', text: '\n\nPagedListTest passed, 3 of 3. The list pages at 60 and keeps its place while a page loads.' },
      { t: 'planState', index: 4, state: 'done' },
      {
        t: 'change',
        files: [
          { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/store/ThreadStore.kt', add: 29, del: 3 },
          { path: 'Compose/shared/src/commonMain/kotlin/fyi/nnx/lumen/ui/ThreadList.kt', add: 41, del: 17 },
          { path: 'Compose/shared/src/desktopTest/kotlin/PagedListTest.kt', add: 18, del: 0, status: 'added' },
        ],
      },
    ],
  });

  // 6. Lumi watches the test.
  add({
    shell: blankShell(
      't-lumi',
      {
        agentId: 'acp:lumi',
        machineId: 'm-buildbox',
        title: 'Lumi is watching PagedListTest',
        access: 'plan',
        run: 'working',
        attention: { kind: 'working', at: at(4 * M), startedAt: at(4 * M) },
        updatedAt: at(4 * M),
      },
      at(4 * M),
    ),
    entries: [
      { type: 'user', id: 'u-lu-1', at: at(4 * M), text: 'Watch the paged list test and tell me when it passes.' },
      { type: 'agent', id: 'a-lu-1', at: at(4 * M), agentId: 'acp:lumi', state: 'working', text: 'Watching PagedListTest in "Paged thread list" on Mac mini. I\'ll tell you here and on your phone when it passes, or the moment it fails.', steps: [] },
    ],
    resume: [{ t: 'wait', ms: 8600 }, { t: 'say', text: '\n\nPagedListTest passed. I told your phone.' }],
  });

  // 7. Finished an hour ago.
  add({
    shell: blankShell(
      't-undo',
      {
        agentId: 'claude',
        model: 'opus-5-5',
        machineId,
        projectId: 'p-lumen',
        title: 'Undo copies the whole session',
        branch: 'undo-session',
        pinned: true,
        worktree: { path: '/Users/dev/Developer/lumen/.lumen/worktrees/t-undo', branch: 'lumen/undo-session', base: 'audit-fixes' },
        ahead: 1,
        pr: { number: 411, url: 'https://github.com/example/lumen/pull/411', state: 'open', checks: 'passing' },
        attention: { kind: 'finished', at: at(1 * H), detail: 'Finished. Edit and Resend now starts from the edited turn.' },
        updatedAt: at(1 * H),
      },
      at(1.3 * H),
    ),
    entries: [
      { type: 'user', id: 'u-un-1', at: at(1.3 * H), checkpoint: 'cp-un-1', text: 'Edit and Resend keeps the turn I edited away. Make it start from the edited turn.' },
      {
        type: 'agent',
        id: 'a-un-1',
        at: at(1.3 * H),
        agentId: 'claude',
        state: 'done',
        workedMs: 8 * M + 2000,
        text: 'Finished. Edit and Resend now starts a session from the edited turn, so the agent never sees the old one. Tests pass.',
        steps: [
          ...Array.from({ length: 11 }, (_, i): P.Step => ({ id: `s-un-r${i}`, kind: 'read', state: 'ok', startedAt: at(1.3 * H), ms: 300, path: `Server/undo_${i}.py` })),
          ...Array.from({ length: 4 }, (_, i): P.Step => ({ id: `s-un-e${i}`, kind: 'edit', state: 'ok', startedAt: at(1.2 * H), ms: 900, path: `Server/undo_${i}.py`, add: 6, del: 2 })),
        ],
      },
    ],
  });

  // Threads outside the inbox, for the Threads list.
  const quiet = (id: string, agentId: string, title: string, projectId: string, mid: string, ago: number, text: string, done = false) =>
    add({
      shell: blankShell(id, { agentId, machineId: mid, projectId, title, attention: { kind: 'none', at: at(ago) }, updatedAt: at(ago), done }, at(ago + 10 * M)),
      entries: [
        { type: 'user', id: `u-${id}`, at: at(ago + 10 * M), text: title + '.' },
        { type: 'agent', id: `a-${id}`, at: at(ago + 10 * M), agentId, state: 'done', workedMs: 5 * M, text, steps: [] },
      ],
    });
  quiet('t-help', 'cursor', 'Help pages for your own server', 'p-site', machineId, 11 * M, 'The Bring Your Own Cloud page is written.');
  quiet('t-ci', 'claude', 'Watching relay CI', 'p-relay', 'm-buildbox', 40 * M, "The relay's checks passed.");
  quiet('t-tray', 'codex', 'Tray icon on a PC at 150%', 'p-lumen', 'm-workpc', 2 * H, 'Finished. The icon is drawn at 24, 30 and 36 px.');
  quiet('t-fold', 'opencode', 'Fold crease rule for sheets', 'p-lumen', machineId, 5 * H, 'Finished. Sheets stay on one page.');
  quiet('t-stun', 'claude', 'Relay health under load', 'p-relay', machineId, 24 * H, 'Finished. 150 requests answer inside 0.75 s.', true);

  const remote: P.RemoteState = {
    enabled: true,
    port: 47611,
    addresses: ['192.168.1.20:47611', 'mac-mini.local:47611'],
    devices: [
      { id: 'd-fold', name: "Sam's Fold", os: 'android', pairedAt: at(6 * D), lastSeenAt: at(2 * H), online: false, pqSeen: true },
      // CRYPTO.md "Links": one connected post-quantum, one an older build (classic) that is told to update.
      { id: 'd-pixel', name: 'Pixel 9', os: 'android', pairedAt: at(2 * D), lastSeenAt: at(1 * M), online: true, pq: true, pqSeen: true },
    ],
  };
  return { machineId, machines, agents: AGENTS(), projects, usage, threads, remote };
}
