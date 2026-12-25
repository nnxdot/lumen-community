// r17-subagents: the threads of Sam's pictures 32 to 39 in the helpers data set (`?data=helpers`): a Claude Code
// reply that started a helper to make a theme, whose hand-back the engine read apart (its totals as fields) and whose
// words after it are a part of their own below the card; a second sub-agent saved before the engine read its wrapper
// apart (the app does it); the helper's own steps, ToolSearch, five failed theme calls and one that worked; the lead's
// own ToolSearch and SendMessage; and a Codex reply whose sub-agent Codex named by its activity.
import type * as P from '../../protocol/types';
import { blankShell, type MockThread, type World } from './world';

const S = 1000,
  M = 60 * S;

/** Claude Code's hand-back exactly as picture 32 and 33 show it. */
const RAW =
  "<tools-used-before-summary>mcp__lumen__theme</tools-used-before-summary>\n\n[Subagent hand-back] The text below is the final report of a subagent this session delegated to.\n\nMade **Plum Static**, saved as `plum-static`. Lumen refused the first tries: the text was too hard to read.\n\nagentId: a7c1f0e2 (for resuming to continue this agent's work if needed)\n<usage>subagent_tokens: 31207 tool_uses: 7 duration_ms: 52110</usage>";

const REFUSED = 'Refused: the text on the ground is 1.9:1 in the dark theme; text must be 4.5:1 or more.';

export function handbackThreads(w: World, now: number): MockThread[] {
  const at = (ago: number) => now - ago;
  const kids = (parent: string, from: number): P.Step[] => [
    { id: `${parent}-ts`, kind: 'tool', state: 'ok', startedAt: at(from * S), ms: 200, title: 'ToolSearch', detail: 'select:mcp__lumen__theme', parent },
    ...Array.from({ length: 5 }, (_, i): P.Step => ({ id: `${parent}-f${i}`, kind: 'tool', state: 'failed', startedAt: at((from - 2 - i * 3) * S), ms: 200, title: 'mcp__lumen__theme', detail: REFUSED, answer: `${REFUSED}\nThe ground is #ff00ff and the text #ff33ff.\nFix the text colour (or the ground) and try again.`, parent })),
    { id: `${parent}-ok`, kind: 'tool', state: 'ok', startedAt: at((from - 20) * S), ms: 200, title: 'mcp__lumen__theme', detail: 'Saved plum-static', parent },
    { id: `${parent}-rd`, kind: 'read', state: 'ok', startedAt: at((from - 22) * S), ms: 100, path: 'themes/plum-static.json', parent },
  ];
  const first: P.AgentEntry = {
    type: 'agent', id: 'hb-a1', at: at(3 * M), agentId: 'claude', model: 'opus-5-5', state: 'done', goesOn: true, workedMs: 47_000,
    text: 'I will start a helper agent. It makes one fun test theme. It will not put the theme on, so your look stays the same.',
    steps: [
      { id: 'hb-ag', kind: 'agent', state: 'ok', startedAt: at(170 * S), ms: 39_814, title: 'general-purpose', detail: 'Create a fun Lumen test theme', answer: 'Made **Cosmic Candy** (`cosmic-candy`): a purple planet with a gold ring.\n\n| | Dark | Light |\n|---|---|---|\n| Ground | `#14112a` | `#f5f2fd` |\n| Gold | `#e0b04a` | `#8a5a00` |\n\nIt passed Lumen\'s reading check on the first try.', used: { tokens: 48_538, toolUses: 4, ms: 39_814, tools: ['mcp__lumen__theme'] } },
      { id: 'hb-ag-ts', kind: 'tool', state: 'ok', startedAt: at(168 * S), ms: 200, title: 'ToolSearch', detail: 'select:mcp__lumen__theme', parent: 'hb-ag' },
      { id: 'hb-ag-t1', kind: 'tool', state: 'ok', startedAt: at(160 * S), ms: 200, title: 'mcp__lumen__theme', detail: 'Saved cosmic-candy', parent: 'hb-ag' },
      { id: 'hb-ag-rd', kind: 'read', state: 'ok', startedAt: at(150 * S), ms: 100, path: 'themes/cosmic-candy.json', parent: 'hb-ag' },
      { id: 'hb-ag-ed', kind: 'edit', state: 'ok', startedAt: at(140 * S), ms: 300, path: 'themes/cosmic-candy.json', add: 2, del: 1, parent: 'hb-ag' },
    ],
  };
  const second: P.AgentEntry = {
    type: 'agent', id: 'hb-a2', at: at(2 * M), agentId: 'claude', model: 'opus-5-5', state: 'done', goesOn: true, workedMs: 61_000,
    text: 'The helper agent made the theme. I checked it, and it is saved. Now an ugly one, as you asked.',
    steps: [
      { id: 'hb-ug', kind: 'agent', state: 'ok', startedAt: at(118 * S), ms: 52_110, title: 'general-purpose', detail: 'Create an ugly Lumen test theme', answer: RAW },
      ...kids('hb-ug', 116),
    ],
  };
  const third: P.AgentEntry = {
    type: 'agent', id: 'hb-a3', at: at(1 * M), agentId: 'claude', model: 'opus-5-5', state: 'done', workedMs: 9_000,
    text: 'Lumen refused its first five tries because some text was too hard to read. The helper found the fix and saved **Plum Static**. It is not on yet: say "use it" and I will put it on.',
    steps: [
      { id: 'hb-ts', kind: 'tool', state: 'ok', startedAt: at(58 * S), ms: 200, title: 'ToolSearch', detail: 'select:SendMessage' },
      { id: 'hb-sm', kind: 'tool', state: 'ok', startedAt: at(57 * S), ms: 2200, title: 'SendMessage', command: 'general-purpose', detail: 'Try once more with the text at #2a0a2a on the pink ground.' },
    ],
    spent: { input: 22_741, output: 81, cacheRead: 44_800 },
  };
  const claude: MockThread = {
    shell: blankShell('t-handback', { agentId: 'claude', model: 'opus-5-5', machineId: w.machineId, projectId: 'p-lumen', title: 'Make a fun test theme with a helper', run: 'idle', updatedAt: at(M) }, at(4 * M)),
    entries: [{ type: 'user', id: 'hb-u', at: at(4 * M), text: 'make a fun test theme with a helper agent, then an ugly one' }, first, second, third],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  };
  const kid = 'codex-thr_kid';
  const codex: MockThread = {
    shell: blankShell('t-codex-sub', { agentId: 'codex', model: 'gpt-6.2-sol', machineId: w.machineId, projectId: 'p-lumen', title: 'Run a subagent to say hi', run: 'idle', updatedAt: at(M) }, at(2 * M)),
    entries: [
      { type: 'user', id: 'cx-u', at: at(2 * M), text: 'can you run a subagent to say h i' },
      {
        type: 'agent', id: 'cx-a1', at: at(2 * M), agentId: 'codex', model: 'gpt-6.2-sol', state: 'done', goesOn: true, workedMs: 9_000,
        text: 'I’ll ask a subagent to say “h i.”',
        steps: [
          { id: kid, kind: 'agent', state: 'ok', startedAt: at(110 * S), ms: 8_000, title: 'Hopper', detail: 'Say h i', background: true, answer: 'h i' },
          { id: `${kid}-x1`, kind: 'run', state: 'ok', startedAt: at(108 * S), ms: 120, command: 'echo h i', output: ['h i'], parent: kid },
        ],
      },
      { type: 'agent', id: 'cx-a2', at: at(100 * S), agentId: 'codex', model: 'gpt-6.2-sol', state: 'done', workedMs: 3_000, text: 'The subagent said “h i.”', steps: [], spent: { input: 22_741, output: 81, cacheRead: 44_800 } },
    ],
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  };
  return [claude, codex];
}
