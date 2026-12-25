// The MCP data set (`?data=mcp`, round 16, lane mcp): the demo, with her servers in Settings → Tools and a turn that
// used several of them, so each step's chip and the summary's count per server can be seen and checked. Worst case
// beside it: a server with a long name, a call that was denied and one still running. Every agent the drivers know is
// installed, so Settings → Tools lists each one's reach.
import type * as P from '../../protocol/types';
import { demo } from './demo';
import { agent, blankShell, type MockThread, type World } from './world';

const S = 1000,
  M = 60 * S;

export const LONG_SERVER = 'acme-internal-knowledge-base-search';

export function mcpWorld(now = Date.now()): World {
  const w = demo(now) as World & { mcp?: P.McpServer[]; mcpIcons?: P.McpServerIcons[]; mcpStates?: P.McpServerState[] };
  const at = (ago: number) => now - ago;
  for (const id of ['claude', 'codex', 'opencode', 'cursor', 'antigravity', 'muse', 'pi']) {
    const a = w.agents.find((x) => x.id === id);
    if (a) a.installed = true;
    else w.agents.push(agent(id, id === 'pi' ? 'Pi' : id[0].toUpperCase() + id.slice(1), '', []));
  }
  if (!w.agents.some((a) => a.id.startsWith('acp:'))) w.agents.push(agent('acp:goose', 'Goose', '', []));
  const value = (key: string, v: string, secret = false): P.McpValue => (secret ? { key, secret: true, set: true } : { key, value: v, secret: false });
  w.mcp = [
    { id: 'mcp-gh', name: 'GitHub', on: true, projects: [], transport: 'stdio', command: 'npx', args: ['-y', '@modelcontextprotocol/server-github'], env: [value('GITHUB_TOKEN', '', true)], headers: [], createdAt: at(9 * M) },
    { id: 'mcp-ln', name: 'linear', on: true, projects: ['p-lumen'], transport: 'http', url: 'https://mcp.linear.app/mcp', env: [], headers: [], createdAt: at(8 * M) },
    { id: 'mcp-kb', name: LONG_SERVER, on: true, projects: [], transport: 'http', url: 'https://kb.acme.example/mcp', env: [], headers: [value('Authorization', '', true)], createdAt: at(7 * M) },
  ];
  // Their own pictures, as the engine sends them (checked, as data: URIs): GitHub's for each look and one tool's
  // own, linear's one for both; the long-named server gave none (the plug stands in).
  const svg = (body: string) => `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">${body}</svg>`)}`;
  const cat = (ink: string) => svg(`<circle cx="8" cy="8" r="7.5" fill="${ink}"/><path d="M5 6.5 6 4l1.6 1.6h0.8L10 4l1 2.5c0 2.2-1.3 3.6-3 3.6S5 8.7 5 6.5z" fill="${ink === '#1f2328' ? '#ffffff' : '#1f2328'}"/>`);
  w.mcpIcons = [
    { server: 'GitHub', icon: { light: cat('#1f2328'), dark: cat('#f0f3f6') }, tools: [{ tool: 'list_pull_requests', icon: { light: svg('<rect x="1" y="1" width="14" height="14" rx="3" fill="#1a7f37"/><path d="M8 4v8M4 8h8" stroke="#fff" stroke-width="2"/>') } }] },
    { server: 'linear', icon: { light: svg('<rect width="16" height="16" rx="4" fill="#5e6ad2"/><path d="M3.5 9.5 6.5 12.5M3.5 6.5l6 6M5 4.2l6.8 6.8M7.6 3.4l5 5" stroke="#fff" stroke-width="1.3"/>') } },
  ];
  // Round 23 settings (polish 17): GitHub started with its tools, linear's sign-in was refused (Sign in… mends it),
  // the long-named one not asked yet.
  w.mcpStates = [
    { server: 'mcp-gh', started: true, tools: 23, at: at(5 * M) },
    { server: 'mcp-ln', started: false, why: 'sign-in', detail: 'it answered 401', at: at(5 * M) },
  ];
  const step = (id: string, title: string, ago: number, state: P.Step['state'] = 'ok', detail?: string): P.Step => ({ id, kind: 'tool', state, startedAt: at(ago), ...(state === 'running' ? {} : { ms: 700 }), title, ...(detail ? { detail } : {}) });
  const steps: P.Step[] = [
    step('m1', 'mcp__lumen__list_threads', 60 * S, 'ok', '12 threads'),
    { id: 'm2', kind: 'read', state: 'ok', startedAt: at(58 * S), ms: 90, path: 'src/upload.ts' },
    step('m3', 'mcp__GitHub__get_issue', 55 * S, 'ok', 'issue 412'),
    step('m4', 'mcp__GitHub__list_pull_requests', 50 * S),
    step('m5', 'mcp__linear__search_issues', 45 * S, 'ok', '3 found'),
    step('m6', `mcp__${LONG_SERVER}__search_documents_by_title_and_body`, 40 * S),
    step('m7', 'mcp__GitHub__create_issue', 35 * S, 'denied'),
    { id: 'm8', kind: 'write', state: 'ok', startedAt: at(30 * S), ms: 12, path: 'notes/upload-issues.md', add: 9, del: 0 },
    { id: 'm9', kind: 'edit', state: 'ok', startedAt: at(25 * S), ms: 12, path: 'src/upload.ts', add: 3, del: 1 },
    { id: 'm10', kind: 'run', state: 'ok', startedAt: at(20 * S), ms: 4 * S, command: 'npm test -- upload', exitCode: 0, output: ['PASS test/upload.test.ts'] },
  ];
  const thread = (id: string, title: string, entries: P.Entry[], over: Partial<P.ThreadShell> = {}): MockThread => ({
    shell: blankShell(id, { agentId: 'claude', model: 'opus-5-5', machineId: w.machineId, projectId: 'p-lumen', title, updatedAt: at(M), attention: { kind: 'finished', at: at(M) }, ...over }, at(5 * M)),
    entries,
    pending: [],
    queue: [],
    files: [],
    allowed: new Set(),
  });
  w.threads.unshift(
    thread('t-mcp-done', 'Triage the upload issues', [
      { type: 'user', id: 'mu', at: at(2 * M), text: 'Look at the open upload issues and what we know about them.' },
      { type: 'agent', id: 'ma', at: at(2 * M), agentId: 'claude', model: 'opus-5-5', state: 'done', text: 'Three issues are open about uploads; 412 is the retry loop.', steps, workedMs: 64 * S },
    ]),
    thread(
      't-mcp-run',
      'Look up the retry docs',
      [
        { type: 'user', id: 'nu', at: at(30 * S), text: 'Find our notes on retries.' },
        { type: 'agent', id: 'na', at: at(30 * S), agentId: 'codex', model: 'gpt-5-6-sol', state: 'working', text: '', steps: [step('n1', 'mcp__lumen__read_thread', 20 * S), step('n2', `mcp__${LONG_SERVER}__search`, 5 * S, 'running')] },
      ],
      { agentId: 'codex', model: 'gpt-5-6-sol', run: 'working', attention: { kind: 'working', at: at(30 * S), startedAt: at(30 * S) } },
    ),
  );
  return w;
}
