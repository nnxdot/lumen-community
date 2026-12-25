// Round 24, lane reply (`?data=order`): the demo, with replies that carry each step's place among their words
// (`Step.textAt`, `AgentEntry.planAt`), and a stand-in that records those places on what it adds, as the engine does.
// - t-paged: the drawing's reply (drawings/agent-replies.html, section 1, Proposed), at work: words, four reads, words,
//   three sub-agents (done, working, failed), words, two edits and a run, "Tests pass.", still writing.
// - t-undo: a finished reply with one sub-agent that thought for a second and answered (drawings/subagent-card.html B).
// - t-order-worst: long words in many scripts, a code fence a step's place falls inside, a plan, and a dozen helpers
//   with long jobs in every state, one of them a helper Lumen started that waits for her.
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { blankShell, type World } from './world';

const S = 1000,
  M = 60 * S;

/** The place of the end of `words` in `text` (UTF-16 units, as the engine counts). */
const after = (text: string, words: string) => {
  const i = text.indexOf(words);
  if (i < 0) throw new Error(`order-set: "${words}" not in the text`);
  return i + words.length;
};

export function orderWorld(now = Date.now()): World {
  const w = demo(now);
  w.order = true;
  const at = (ago: number) => now - ago;

  // ---- the drawing's reply, at work ----
  const paged = w.threads.find((t) => t.shell.id === 't-paged')!;
  paged.shell = { ...paged.shell, title: 'OpenCode usage at 0%', attention: { kind: 'working', at: at(2 * M), startedAt: at(112 * S), detail: 'npm test usage', step: 'run' } };
  const u = paged.entries[0] as P.UserEntry;
  u.text = 'Usage meters show 0% for OpenCode, find out why and fix it';
  const a = paged.entries[1] as P.AgentEntry;
  const text = "I'll look at how usage is read first.\n\nThree places read it. I'll send a helper to each.\n\nAll three came back. The meter reads the wrong field in `usage.ts`; fixing it now and running the tests.\n\nTests pass.";
  const t1 = after(text, 'read first.'),
    t2 = after(text, 'helper to each.'),
    t3 = after(text, 'running the tests.');
  a.text = text;
  a.plan = undefined;
  a.steps = [
    { id: 'o-r1', kind: 'read', state: 'ok', startedAt: at(110 * S), ms: 300, path: 'app/src/lib/usage.ts', textAt: t1 },
    { id: 'o-r2', kind: 'read', state: 'ok', startedAt: at(109 * S), ms: 300, path: 'crates/lumen-engine/src/usage.rs', textAt: t1 },
    { id: 'o-r3', kind: 'read', state: 'ok', startedAt: at(108 * S), ms: 300, path: 'app/src/lib/screens/UsageCard.svelte', textAt: t1 },
    { id: 'o-r4', kind: 'read', state: 'ok', startedAt: at(107 * S), ms: 300, path: 'crates/lumen-engine/src/agents/opencode.rs', textAt: t1 },
    { id: 'o-a1', kind: 'agent', state: 'ok', startedAt: at(100 * S), ms: 70 * S, title: 'Explore', detail: 'Find where the engine reads usage', answer: 'It reads `used_pct` from the agent\'s own report in `usage.rs`, and never the monthly window.\n\nThe monthly window is in `limits.monthly`, which OpenCode fills and the reader skips.', textAt: t2 },
    { id: 'o-a1a', kind: 'think', state: 'ok', startedAt: at(99 * S), ms: 1200, detail: 'Where does usage come from', parent: 'o-a1' },
    { id: 'o-a1b', kind: 'search', state: 'ok', startedAt: at(97 * S), ms: 800, detail: 'used_pct', parent: 'o-a1' },
    { id: 'o-a1c', kind: 'read', state: 'ok', startedAt: at(90 * S), ms: 400, path: 'crates/lumen-engine/src/usage.rs', parent: 'o-a1' },
    { id: 'o-a2', kind: 'agent', state: 'running', startedAt: at(52 * S), title: 'general-purpose', detail: 'Check how the app draws the meter', textAt: t2 },
    { id: 'o-a2a', kind: 'read', state: 'ok', startedAt: at(50 * S), ms: 400, path: 'app/src/lib/screens/UsageCard.svelte', parent: 'o-a2' },
    { id: 'o-a2b', kind: 'run', state: 'running', startedAt: at(20 * S), command: 'npm test usage', parent: 'o-a2' },
    { id: 'o-a3', kind: 'agent', state: 'failed', startedAt: at(62 * S), ms: 31 * S, title: 'general-purpose', detail: 'Write tests for the monthly window', why: 'npm install was denied', textAt: t2 },
    { id: 'o-a3a', kind: 'run', state: 'denied', startedAt: at(40 * S), ms: 0, command: 'npm install', parent: 'o-a3' },
    { id: 'o-e1', kind: 'edit', state: 'ok', startedAt: at(30 * S), ms: 900, path: 'app/src/lib/usage.ts', add: 6, del: 1, textAt: t3 },
    { id: 'o-e2', kind: 'edit', state: 'ok', startedAt: at(28 * S), ms: 900, path: 'app/src/lib/usage.test.ts', add: 24, textAt: t3 },
    { id: 'o-e3', kind: 'run', state: 'ok', startedAt: at(25 * S), ms: 4100, command: 'npm test usage', textAt: t3 },
  ];
  paged.resume = [{ t: 'say', text: ' One more thing, as you asked: Codex reads its limits from the same place.' }];

  // ---- a finished reply with one sub-agent ----
  const undo = w.threads.find((t) => t.shell.id === 't-undo')!;
  const ua = undo.entries.find((e) => e.type === 'agent') as P.AgentEntry;
  const ut = "I'll ask a quick helper what the agent can see.\n\nIt's on Medium, not High: the thread's effort never reached Antigravity. Fixed in `effort.rs`, and the tests pass.";
  const u1 = after(ut, 'agent can see.'),
    u2 = after(ut, 'reached Antigravity.');
  ua.text = ut;
  ua.steps = [
    { id: 'o-ur1', kind: 'read', state: 'ok', startedAt: at(1.3 * 60 * M), ms: 300, path: 'crates/lumen-engine/src/effort.rs', textAt: 0 },
    { id: 'o-ua', kind: 'agent', state: 'ok', startedAt: at(1.29 * 60 * M), ms: 8 * S, title: 'Antigravity', detail: 'Quick question, no tools needed: what is your current access / permission level and reasoning effort?', answer: 'It can read, write, edit and run commands, but can\'t see which approval mode it is under. Its effort is Medium (0.30).', used: { tokens: 1204, toolUses: 0, ms: 8 * S }, textAt: u1 },
    { id: 'o-uat', kind: 'think', state: 'ok', startedAt: at(1.29 * 60 * M), ms: 1000, detail: 'What level am I on', parent: 'o-ua' },
    { id: 'o-ue1', kind: 'edit', state: 'ok', startedAt: at(1.25 * 60 * M), ms: 900, path: 'crates/lumen-engine/src/effort.rs', add: 4, del: 1, textAt: u2 },
    { id: 'o-ue2', kind: 'run', state: 'ok', startedAt: at(1.24 * 60 * M), ms: 6200, command: 'cargo test effort', textAt: u2 },
  ];

  // ---- the worst case ----
  const wt = [
    'Première étape : 読み込み 🌍🚀 — I read the long one first: `crates/lumen-engine/src/agents/opencode_go_with_a_very_long_name_that_never_breaks.rs`.',
    '```ts\nconst used = report.limits.monthly?.used_pct ?? 0; // the step comes inside this fence\nconst left = 100 - used;\n```',
    'مرحبا — then a dozen helpers, each with a long job.',
    'All twelve came back (or did not). Done.',
  ].join('\n\n');
  const w1 = after(wt, 'never_breaks.rs`.'),
    wIn = after(wt, '// the step comes'),
    w2 = after(wt, 'each with a long job.');
  const STATES: P.StepState[] = ['ok', 'running', 'failed', 'stopped', 'ok', 'ok', 'running', 'failed', 'ok', 'stopped', 'ok'];
  const JOBS = [
    'Find every place that reads the monthly usage window across the engine, the relay and the three apps, and list them with their line numbers',
    'Check how the meter draws 0% when the report has no monthly window at all, on a phone, the Fold and a computer',
    'Write tests for the monthly window and run them',
    'Ask OpenCode Go what it reports for a free plan',
    'Ｆｕｌｌ－ｗｉｄｔｈ ｊｏｂ ｎａｍｅ ｔｈａｔ ｒｕｎｓ ｏｎ ａｎｄ ｏｎ',
    'Read crates/lumen-engine/src/agents/opencode_go_with_a_very_long_name_that_never_breaks.rs',
    '使用量のメーターがなぜ0%なのかを調べて、修正案を出してください',
    'Run the whole usage suite',
    '🧪🧪🧪',
    'Stop the dev server it left running',
    'x',
  ];
  const worst = {
    shell: blankShell(
      't-order-worst',
      { agentId: 'claude', model: 'opus-5-5', effort: 'high', machineId: w.machineId, projectId: 'p-lumen', title: 'Worst case: a reply in order with a dozen helpers', updatedAt: at(9 * M) },
      at(30 * M),
    ),
    entries: [
      { type: 'user', id: 'u-ow-1', at: at(30 * M), text: 'Find out why usage reads 0% everywhere, with as many helpers as you need.' } as P.Entry,
      {
        type: 'agent',
        id: 'a-ow-1',
        at: at(30 * M),
        agentId: 'claude',
        model: 'opus-5-5',
        state: 'done',
        workedMs: 21 * M + 4000,
        text: wt,
        planAt: w1,
        plan: [
          { text: 'Read the reader', state: 'done' },
          { text: 'Send helpers', state: 'done' },
          { text: 'Fix the meter', state: 'doing' },
        ],
        steps: [
          { id: 'o-w0', kind: 'think', state: 'ok', startedAt: at(30 * M), ms: 4000, detail: 'Where to start', textAt: 0 },
          { id: 'o-w1', kind: 'read', state: 'ok', startedAt: at(29 * M), ms: 300, path: 'crates/lumen-engine/src/agents/opencode_go_with_a_very_long_name_that_never_breaks.rs', textAt: w1 },
          { id: 'o-w2', kind: 'search', state: 'ok', startedAt: at(28 * M), ms: 600, detail: 'used_pct', textAt: wIn },
          ...JOBS.flatMap((job, i): P.Step[] => [
            {
              id: `o-wa${i}`,
              kind: 'agent',
              state: STATES[i],
              startedAt: at(27 * M - i * S),
              ...(STATES[i] === 'running' ? {} : { ms: (i + 1) * 47 * S }),
              title: i % 3 === 0 ? 'Explore' : 'general-purpose',
              detail: job,
              ...(STATES[i] === 'ok' ? { answer: i === 0 ? 'Fourteen places. The engine reads `used_pct` in `usage.rs`; the relay passes it on untouched; each app reads `pct`, which is never set for OpenCode.\n\n| Where | Reads |\n|---|---|\n| usage.rs | used_pct |\n| UsageCard | pct |' : `Done: ${job.slice(0, 40)}` } : {}),
              ...(STATES[i] === 'failed' ? { why: 'The command was denied: npm install needs Full access' } : {}),
              ...(STATES[i] === 'stopped' ? { why: 'Stopped with its turn' } : {}),
              textAt: w2,
            },
            { id: `o-wa${i}k`, kind: 'read', state: STATES[i] === 'running' ? 'running' : 'ok', startedAt: at(26 * M - i * S), ...(STATES[i] === 'running' ? {} : { ms: 400 }), path: `app/src/lib/usage-${i}.ts`, parent: `o-wa${i}` },
          ]),
          { id: 'o-wh', kind: 'agent', state: 'running', startedAt: at(25 * M), title: 'Antigravity', detail: 'Install the test runner and write the monthly window tests', thread: 't-order-helper', textAt: w2 },
          { id: 'o-we', kind: 'edit', state: 'ok', startedAt: at(10 * M), ms: 900, path: 'app/src/lib/usage.ts', add: 6, del: 1, textAt: wt.length },
        ],
      } as P.Entry,
    ],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set<string>(),
  };
  const helper = {
    shell: blankShell(
      't-order-helper',
      {
        agentId: 'antigravity',
        model: 'gemini-4-neon',
        effort: 'medium',
        machineId: w.machineId,
        projectId: 'p-lumen',
        title: 'Antigravity: Install the test runner',
        run: 'waiting',
        attention: { kind: 'request', at: at(2 * M), tool: 'run', detail: 'npm install' },
        sideOf: { threadId: 't-order-worst', kind: 'helper', entryId: 'a-ow-1' },
        updatedAt: at(2 * M),
      },
      at(25 * M),
    ),
    entries: [
      { type: 'user', id: 'u-oh-1', at: at(25 * M), text: 'Install the test runner and write the monthly window tests' } as P.Entry,
      { type: 'agent', id: 'a-oh-1', at: at(25 * M), agentId: 'antigravity', state: 'working', text: 'I need the test runner first.', steps: [{ id: 'o-oh-r', kind: 'read', state: 'ok', startedAt: at(24 * M), ms: 300, path: 'package.json' }] } as P.Entry,
    ],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set<string>(),
  };
  w.threads.push(worst as never, helper as never);
  return w;
}
