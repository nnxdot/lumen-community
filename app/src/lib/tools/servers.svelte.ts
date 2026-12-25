// Her own MCP servers (docs/TOOLS.md), as Settings → Tools shows them: read once when the part opens, then kept by the
// engine's `mcp` events. Nothing runs while nothing changes.
import type { App } from '../state/app.svelte';
import type { Agent, McpServer, McpServerIcons, McpServerPut, McpServerState } from '../protocol/types';

export const mcp = $state<{ servers: McpServer[]; keystore: boolean; read: boolean; icons: McpServerIcons[]; states: McpServerState[]; asking: string[] }>({
  servers: [],
  keystore: true,
  read: false,
  icons: [],
  // Round 23 settings (polish 17, feature `mcp-state`): whether each started when the engine last asked it, and the
  // ones Try again has just asked about (until the engine says).
  states: [],
  asking: [],
});

/** What the engine last found of one server (round 23 settings); `undefined` where it hasn't asked it as it is now. */
export const stateOf = (id: string) => mcp.states.find((x) => x.server === id);

/** Round 23 settings (polish 17): the agents on this computer that get her servers in a thread (docs/TOOLS.md, "How
 *  each agent is given the tools"): Prism, Claude Code, Codex, OpenCode, Pi, Antigravity through ACP and every ACP agent;
 *  Muse for gateway servers and native servers without secrets; Cursor never in a thread (it reads servers only from its own files). */
export function agentsFor(s: McpServer, agents: Agent[]): Agent[] {
  const secret = [...(s.env ?? []), ...(s.headers ?? [])].some((v) => v.secret);
  const seen = new Set<string>();
  return agents.filter((a) => {
    const kind = a.base ?? a.id;
    if (!a.installed || a.bot || seen.has(kind)) return false;
    const gets = ['harness', 'claude', 'codex', 'opencode', 'pi', 'antigravity'].includes(kind) || kind.startsWith('acp:') || (kind === 'muse' && (!secret || s.gateway));
    if (gets) seen.add(kind);
    return gets;
  });
}

let off: (() => void) | null = null;

/** Reads the list and follows its changes while Settings → Tools is open; the returned function stops following. */
export function follow(app: App): () => void {
  if (!app.has('mcp-servers')) {
    mcp.read = true;
    return () => {};
  }
  void app.engine
    .call('mcp.list', {})
    .then((r) => {
      mcp.servers = r.servers;
      mcp.keystore = r.keystore;
      mcp.icons = r.icons ?? [];
      mcp.states = r.states ?? [];
    })
    .catch(() => {})
    .finally(() => (mcp.read = true));
  off?.();
  const stop = app.engine.listen((f) => {
    if (f.event === 'mcp') {
      const d = f.data as { servers: McpServer[]; icons?: McpServerIcons[]; states?: McpServerState[] };
      mcp.servers = d.servers;
      mcp.icons = d.icons ?? [];
      mcp.states = d.states ?? [];
      // A server Try again asked about is no longer "asking" once the engine says what it found as it is now.
      mcp.asking = mcp.asking.filter((id) => !mcp.states.some((x) => x.server === id));
    }
  });
  off = stop;
  return () => {
    stop();
    if (off === stop) off = null;
  };
}

let kept: App | null = null;
/** Round 16: a thread that shows an MCP step reads her servers and their icons once, and keeps them as they change
 *  (one call, then the engine's `mcp` events; nothing runs while nothing changes). */
export function once(app: App) {
  if (kept === app || !app.has('mcp-servers')) return;
  kept = app;
  void app.engine
    .call('mcp.list', {})
    .then((r) => {
      if (!mcp.read) {
        mcp.servers = r.servers;
        mcp.keystore = r.keystore;
      }
      mcp.icons = r.icons ?? [];
    })
    .catch(() => {});
  app.engine.listen((f) => {
    if (f.event === 'mcp') {
      const d = f.data as { servers: McpServer[]; icons?: McpServerIcons[]; states?: McpServerState[] };
      mcp.servers = d.servers;
      mcp.icons = d.icons ?? [];
      mcp.states = d.states ?? [];
    }
  });
}

/** A server as `mcp.put` takes it back: what it is now, with a change. Secrets go without values (the kept ones stay). */
export function asPut(live: McpServer, change: Partial<McpServerPut> = {}): McpServerPut {
  const s = $state.snapshot(live) as McpServer;
  return {
    id: s.id,
    name: s.name,
    on: s.on,
    projects: s.projects ?? [],
    transport: s.transport,
    ...(s.transport === 'stdio' ? { command: s.command, args: s.args ?? [], env: (s.env ?? []).map((v) => (v.secret ? { key: v.key, secret: true } : v)) } : { url: s.url, headers: (s.headers ?? []).map((v) => (v.secret ? { key: v.key, secret: true } : v)) }),
    ...change,
  };
}

/** Round 23 settings: Try again on a server that didn't start (`mcp.check`); its line says it is asked until the
 *  engine's next `mcp` event names it. */
export async function checkAgain(app: App, id: string) {
  if (!mcp.asking.includes(id)) mcp.asking = [...mcp.asking, id];
  mcp.states = mcp.states.filter((x) => x.server !== id);
  try {
    await app.engine.call('mcp.check', { id });
  } catch (e) {
    mcp.asking = mcp.asking.filter((x) => x !== id);
    app.fail(e);
  }
}

/** What a server runs, in one line: its command and arguments, or its address. */
export function what(s: McpServer): string {
  return s.transport === 'http' ? (s.url ?? '') : [s.command ?? '', ...(s.args ?? [])].join(' ');
}

/** Words for a command line, split as a shell would split plain words and simple quotes. */
export function words(line: string): string[] {
  const out: string[] = [];
  const re = /"([^"]*)"|'([^']*)'|(\S+)/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(line))) out.push(m[1] ?? m[2] ?? m[3]);
  return out;
}
