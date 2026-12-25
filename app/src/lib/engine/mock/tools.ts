// Her own MCP servers in the MockEngine (docs/TOOLS.md): mcp.list, mcp.put, mcp.remove. Loaded the first time one is
// called. It behaves as lumen-engine does: a name is a short word and never "lumen", a program needs its command and
// an address http(s), a secret's value is kept (here in memory) and never sent back, a secret sent without a value
// keeps the kept one.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

interface Inside {
  w: World & { mcp?: P.McpServer[]; mcpSecrets?: Map<string, string>; noKeystore?: boolean; mcpIcons?: P.McpServerIcons[]; mcpStates?: P.McpServerState[] };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  now(): number;
}
const bad = (m: string) => new EngineError('bad-request', m);
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
const oneLine = (s: string) => !/[\r\n\0]/.test(s);
let n = 0;

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  const w = m.w;
  w.mcp ??= [];
  w.mcpSecrets ??= new Map();
  switch (method) {
    case 'mcp.discover': {
      const skill = { id: 'skill_demo', name: 'Review', description: 'Check a proposed change.', source: 'Demo', path: '.agents/skills/review/SKILL.md' };
      if (p.skill && p.skill !== skill.id) throw bad('Unknown skill');
      return p.skill ? { skills: [], candidates: [], body: '# Review\nRead the diff and run focused tests.' } :
        { skills: [skill], candidates: [{ source: 'Demo', omitted: false, server: { name: 'docs', command: 'demo-docs', transport: 'stdio', on: false, gateway: true } }] };
    }
    case 'mcp.apps': {
      const thread = w.threads.find(t => t.shell.id === p.threadId);
      const t = thread?.shell;
      const reply = thread?.entries?.findLast(e => e.type === 'agent');
      const server = w.mcp.find(s => t && s.gateway && s.command === 'demo-docs' && s.on &&
        s.exceptions?.includes(t.id) && (!s.projects?.length || s.projects.includes(t.projectId ?? '')));
      if (!t || !reply || !server || t.lumenTools === false) {
        if (p.id) throw bad('App expired');
        return { cards: [] };
      }
      const id = `app_${server.id}_${t.id}_${reply.id}`;
      if (!p.id) return { cards: [{ id, entryId: reply.id, server: server.name, tool: 'show' }] };
      if (p.id !== id) throw bad('App expired');
      if (!p.tool) return { cards: [], input: '{}', html: demoApp, result: demoResult('Demo document') };
      if (p.tool !== 'refresh' || t.access === 'plan') throw bad('Tool unavailable');
      return { cards: [], result: demoResult('Demo document refreshed') };
    }
    case 'mcp.revoke': {
      const s = w.mcp.find(x => x.id === p.id);
      if (!s) throw bad('Unknown server');
      s.on = false;
      if (s.gateway) s.exceptions = [];
      for (const k of ['headers', 'env'] as const) {
        s[k] = s[k]?.filter(v => {
          if (v.secret) w.mcpSecrets!.delete(`${s.id}/${v.key}`);
          return !v.secret && !/^(authorization|proxy-authorization|cookie|x-api-key)$/i.test(v.key);
        });
      }
      w.mcpStates = w.mcpStates?.filter(x => x.server !== s.id);
      m.emit('mcp', { servers: clone(w.mcp), states: clone(w.mcpStates ?? []) });
      return {};
    }
    case 'mcp.attach': {
      const s = w.mcp.find(x => x.id === p.id);
      const t = w.threads.find(x => x.shell.id === p.threadId)?.shell;
      if (!s || !t || t.sideOf || typeof p.attached !== 'boolean') throw bad('Unknown server or conversation');
      if (p.attached && (!s.on || (s.projects?.length && !s.projects.includes(t.projectId ?? '')))) throw bad('Server unavailable');
      s.exceptions = (s.exceptions ?? []).filter(id => id !== t.id);
      if (p.attached === !!s.gateway) s.exceptions.push(t.id);
      m.emit('mcp', { servers: clone(w.mcp), states: clone(w.mcpStates ?? []) });
      return {};
    }
    case 'mcp.list':
      return { servers: clone(w.mcp), keystore: !w.noKeystore, ...(w.mcpIcons?.length ? { icons: clone(w.mcpIcons) } : {}), ...(w.mcpStates?.length ? { states: clone(w.mcpStates) } : {}) };
    case 'mcp.put':
      return { server: put(m, p as unknown as P.McpServerPut) };
    case 'mcp.remove': {
      const i = w.mcp.findIndex((s) => s.id === p.id);
      if (i < 0) throw new EngineError('not-found', 'no such server');
      const [s] = w.mcp.splice(i, 1);
      for (const v of [...(s.env ?? []), ...(s.headers ?? [])]) w.mcpSecrets.delete(`${s.id}/${v.key}`);
      m.emit('mcp', { servers: clone(w.mcp) });
      return {};
    }
    // Round 23 settings (polish 17): asked again, a server that didn't start starts (the demo's sign-in is mended).
    case 'mcp.check': {
      const s = w.mcp.find((x) => x.id === p.id);
      if (!s) throw new EngineError('not-found', 'no such server');
      w.mcpStates = [...(w.mcpStates ?? []).filter((x) => x.server !== s.id), { server: s.id, started: true, tools: 9, at: m.now() }];
      m.emit('mcp', { servers: clone(w.mcp), ...(w.mcpIcons?.length ? { icons: clone(w.mcpIcons) } : {}), states: clone(w.mcpStates) });
      return {};
    }
  }
  throw bad(method);
}

function put(m: Inside, q: P.McpServerPut): P.McpServer {
  const w = m.w;
  const name = (q.name ?? '').trim();
  if (!/^[A-Za-z0-9_-]{1,32}$/.test(name) || name.toLowerCase() === 'lumen') throw bad('name: 1 to 32 letters, digits, - or _, and not lumen');
  const http = q.transport === 'http';
  if (!http && !(q.command ?? '').trim()) throw bad('command: the program to start');
  if (http && !/^https?:\/\/\S+$/.test((q.url ?? '').trim())) throw bad('url: an http(s) address');
  const old = q.id ? w.mcp!.find((s) => s.id === q.id) : undefined;
  if (q.id && !old) throw new EngineError('not-found', 'no such server');
  if (w.mcp!.some((s) => s.name.toLowerCase() === name.toLowerCase() && s.id !== q.id)) throw new EngineError('conflict', 'another server has that name');
  const values = (http ? q.headers : q.env) ?? [];
  if (values.some((v) => v.secret) && w.noKeystore) throw bad('this computer has no keystore Lumen can use, so a server here can hold no secret');
  const id = old?.id ?? `mcp-${++n}-${m.now().toString(36)}`;
  const gateway = q.gateway ?? !!old?.gateway;
  const moved = old && (old.command !== q.command || old.url !== q.url || JSON.stringify(old.args ?? []) !== JSON.stringify(q.args ?? []));
  if (gateway && http && values.some(v => !v.secret && /^(authorization|proxy-authorization|cookie|x-api-key)$/i.test(v.key.trim()))) throw bad('Store gateway credentials as secrets');
  if (gateway && moved && values.some(v => v.secret && !v.value)) throw bad('Enter credentials again for this new address or program');
  const was = old ? (http ? old.headers : old.env) ?? [] : [];
  const kept: P.McpValue[] = values.map((v) => {
    const key = v.key.trim();
    if (!key || !oneLine(key) || (v.value && !oneLine(v.value))) throw bad(`${v.key}: a name and a value on one line`);
    if (!v.secret) return { key, value: v.value ?? '' };
    if (v.value) w.mcpSecrets!.set(`${id}/${key}`, v.value);
    else if (!was.some((x) => x.key === key && x.secret && x.set)) throw bad(`${key}: the secret's value`);
    return { key, secret: true, set: true };
  });
  for (const v of [...(old?.env ?? []), ...(old?.headers ?? [])]) {
    if (v.secret && !kept.some(k => k.secret && k.key === v.key)) w.mcpSecrets!.delete(`${id}/${v.key}`);
  }
  const s: P.McpServer = {
    ...(gateway ? { gateway } : {}),
    ...(old?.exceptions && gateway === !!old.gateway && !(gateway && moved) ? { exceptions: old.exceptions } : {}),
    id,
    name,
    on: q.on ?? true,
    ...(q.projects?.length ? { projects: q.projects } : {}),
    transport: http ? 'http' : 'stdio',
    ...(http ? { url: q.url!.trim() } : { command: q.command!.trim(), ...(q.args?.length ? { args: q.args } : {}) }),
    ...(kept.length ? (http ? { headers: kept } : { env: kept }) : {}),
    createdAt: old?.createdAt ?? m.now(),
  };
  const i = w.mcp!.findIndex((x) => x.id === id);
  if (i >= 0) w.mcp![i] = s;
  else w.mcp!.push(s);
  m.emit('mcp', { servers: clone(w.mcp!) });
  return clone(s);
}

const demoResult = (text: string) => JSON.stringify({ content: [{ type: 'text', text }] });
const demoApp = `<p id="status"></p><button disabled>Refresh</button>
<script>
const statusLine = document.querySelector('p');
const refresh = document.querySelector('button');
const send = message => parent.postMessage({ jsonrpc:'2.0', ...message }, '*');
addEventListener('message', e => {
  if (e.source !== parent || e.data?.jsonrpc !== '2.0') return;
  const m = e.data;
  if (m.id === 1) send({ method: 'ui/notifications/initialized' });
  if (m.method === 'ui/notifications/tool-result' || m.id === 2) {
    statusLine.textContent = m.error?.message ?? (m.result ?? m.params).content[0].text;
    refresh.disabled = false;
  }
});
refresh.onclick = () => {
  refresh.disabled = true;
  send({ id: 2, method: 'tools/call', params: { name: 'refresh', arguments: {} } });
};
send({ id: 1, method: 'ui/initialize', params: { protocolVersion: '2026-01-26' } });
</script>`;
