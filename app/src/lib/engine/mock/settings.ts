// Settings in the MockEngine (docs/SETTINGS.md): settings.get and settings.set, and acp.put and acp.remove for the
// ACP agents. Loaded the first time one is called, so the browser's first script does not carry it. It behaves as
// lumen-engine does: one wrong field changes nothing, a device may not make Full access the default or rename the
// computer, an agent at work cannot be changed, and an environment's values are never sent back.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import { agent } from './world';
import { tidyStars } from '../../newthread/stars';
import { tidyOrders } from '../../inbox/order';
import { setFolders, tidyOrders as foldersLeaveOrders } from './folders';
import { demoFolders } from './folders-demo';
import type { World, MockThread } from './world';

interface Inside {
  w: World;
  threads: Map<string, MockThread>;
  opts: { client: boolean; still?: boolean };
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  later(fn: () => void, ms: number): void;
}

export const DEFAULT_SETTINGS = (): P.Settings => ({ defaultModels: {}, defaultEfforts: {}, defaultAccess: 'acceptEdits', defaultWorktree: false });
const plain = (s: string) => !/\p{Cc}/u.test(s);
const bad = (m: string) => new EngineError('bad-request', m);

/** The settings a world has, made the first time they are asked for. */
export function settingsOf(w: World): P.Settings {
  return (w.settings ??= demoFolders(w, DEFAULT_SETTINGS()));
}

export async function handle(m: Inside, method: P.Method, p: Record<string, unknown>): Promise<unknown> {
  if (method.startsWith('memory.')) return (await import('./memory')).handle(m as never, method, p);
  const w = m.w;
  const local = !m.opts.client;
  switch (method) {
    case 'settings.get': {
      const self = w.machines.find((x) => x.self);
      return {
        settings: settingsOf(w),
        about: { version: '0.1.0-mock', protocol: 1, os: self?.os ?? 'mac', arch: 'aarch64', hostName: w.hostName ?? self?.name ?? 'mac-mini', startedAt: w.startedAt ?? Date.now() - 3_600_000, pid: 4242, ...(local ? { dataDir: '/Users/you/Library/Application Support/LumenNext' } : {}) },
        ...(local ? { acp: (w.acp ?? []).map((a) => ({ id: a.id, ...(a.name ? { name: a.name } : {}), command: a.command, arguments: a.arguments, env: Object.keys(a.env).sort(), ...(a.bot ? { bot: true } : {}) })) } : {}),
        ...(local ? { instances: instancesOf(w) } : {}),
      };
    }
    case 'settings.set':
      return { settings: set(m, p as P.SettingsSetParams, local) };
    case 'acp.put':
      return acpPut(m, p as P.Params<'acp.put'>);
    case 'acp.remove':
      acpRemove(m, String(p.id));
      return {};
    // r11-more (AGENTSETUP.md, "Several of one agent").
    case 'instance.put':
      return instancePut(m, p as P.Params<'instance.put'>);
    case 'instance.remove':
      instanceRemove(m, String(p.id));
      return {};
    // r13-agents: an agent's own environment values (mock/agent-env.ts).
    case 'agent.env':
    case 'agent.envSet':
      return (await import('./agent-env')).handle(m, method, p);
    case 'programs.find': {
      // In the mock a program is found unless its name says it is missing; uv and goose are here, the rest not.
      const names = (p.names as string[]) ?? [];
      return { found: names.filter((n) => ['uvx', 'uv', 'goose', 'npx', 'claude', 'codex', 'opencode'].includes(n)) };
    }
    case 'engine.cost': {
      // Round 5: a quiet engine and app, their CPU time growing with the clock (0.4% and 0.9% of one core).
      const up = Math.max(0, Date.now() - (w.startedAt ?? Date.now() - 3_600_000));
      const appPid = typeof p.appPid === 'number' ? p.appPid : undefined;
      return {
        engine: { cpuMs: 1200 + Math.floor(up * 0.004), memBytes: 19 * 1048576 },
        ...(appPid !== undefined && local ? { app: { cpuMs: 3400 + Math.floor(up * 0.009), memBytes: 31 * 1048576 } } : {}),
      };
    }
  }
  throw bad(method);
}

function set(m: Inside, q: P.SettingsSetParams, local: boolean): P.Settings {
  const w = m.w;
  const known = w.agents.map((a) => a.id);
  const next: P.Settings = JSON.parse(JSON.stringify(settingsOf(w)));
  if (q.defaultAgent !== undefined) {
    if (q.defaultAgent === '') delete next.defaultAgent;
    else if (known.includes(q.defaultAgent)) next.defaultAgent = q.defaultAgent;
    else throw bad(`defaultAgent: no agent ${q.defaultAgent}`);
  }
  for (const key of ['defaultModels', 'defaultEfforts'] as const) {
    for (const [a, v] of Object.entries(q[key] ?? {})) {
      if (!known.includes(a)) throw bad(`${key}: no agent ${a}`);
      if (v === '') delete next[key][a];
      else if ([...v].length > 200 || !plain(v)) throw bad(`${key}: too long`);
      else next[key][a] = v;
    }
  }
  if (q.defaultAccess !== undefined) {
    if (q.defaultAccess === 'fullAccess' && !local) throw new EngineError('unauthorized', 'at the computer');
    next.defaultAccess = q.defaultAccess;
  }
  if (q.defaultWorktree !== undefined) next.defaultWorktree = q.defaultWorktree;
  // r26-helpers: the level helpers start at; "" takes it back to the agent's ask (absent).
  if (q.helperAccess !== undefined) {
    if (q.helperAccess === '') delete next.helperAccess;
    else if (q.helperAccess === 'fullAccess' && !local) throw new EngineError('unauthorized', 'at the computer');
    else next.helperAccess = q.helperAccess;
  }
  // Round 9 (PROTOCOL-2.md, "Archive, tags and folders"): the rule, then the clock looks at once.
  if (q.autoDone !== undefined) {
    const a = q.autoDone;
    if (!Number.isInteger(a.days) || a.days < 0 || a.days > 365) throw bad('autoDone: 0 to 365 days');
    if (!a.days && !a.merged) delete next.autoDone;
    else next.autoDone = a;
  }
  if (q.autoArchive !== undefined) {
    const a = q.autoArchive;
    if (a.when === 'afterDays' && !(Number.isInteger(a.days) && a.days >= 1 && a.days <= 365)) throw bad('autoArchive: 1 to 365 days');
    if (a.when === 'off') delete next.autoArchive;
    else next.autoArchive = a;
  }
  // PROTOCOL-2.md, "Keeping the computer awake": absent is on, so only off is written.
  if (q.keepAwake !== undefined) {
    if (q.keepAwake) delete next.keepAwake;
    else next.keepAwake = false;
  }
  // r23-inbox: "Name new threads", absent is on.
  if(q.utilityModels) {
    next.utilityModels={...next.utilityModels};
    for(const [id,name] of Object.entries(q.utilityModels)) {
      if(name)next.utilityModels[id]=name;
      else delete next.utilityModels[id];
    }
  }
  if (q.nameThreads !== undefined) {
    if (q.nameThreads) delete next.nameThreads;
    else next.nameThreads = false;
  }
  if (q.machineName !== undefined) {
    if (!local) throw new EngineError('unauthorized', 'at the computer');
    const n = q.machineName.trim();
    if (!n) delete next.machineName;
    else if ([...n].length > 64 || !plain(n)) throw bad('machineName: 1 to 64 characters');
    else next.machineName = n;
  }
  // THEMES.md: the computer's default theme ("" is Next); mock/themes.ts checks the id on theme.use.
  if (q.defaultTheme !== undefined) {
    if (q.defaultTheme === '' || q.defaultTheme === 'lumen') delete next.defaultTheme;
    else next.defaultTheme = q.defaultTheme;
  }
  // TOOLS.md: "Let threads use Lumen", written only when off.
  if (q.threadsUseLumen !== undefined) {
    if (q.threadsUseLumen) delete next.threadsUseLumen;
    else next.threadsUseLumen = false;
  }
  // r22-reach (REACH.md): reaching her other computers, as the engine keeps it.
  if (q.threadsReach !== undefined) next.threadsReach = q.threadsReach;
  if (q.reachComputers !== undefined) {
    if (q.reachComputers.length) next.reachComputers = q.reachComputers;
    else delete next.reachComputers;
  }
  if (q.reachAlways !== undefined) {
    const keep = (next.reachAlways ?? []).filter((x) => q.reachAlways!.includes(x));
    if (keep.length) next.reachAlways = keep;
    else delete next.reachAlways;
  }
  // r23-dictionary: her whole list, as lumen-engine keeps it (settings.rs `dictionary`).
  if (q.dictionary !== undefined) {
    const d = dictionary(q.dictionary);
    if (d.length) next.dictionary = d;
    else delete next.dictionary;
  }
  // Round 26 (lane newthread): her stars, as lumen-engine keeps them (lumen-proto `favourites.rs`).
  if (q.favourites !== undefined) {
    const f = tidyStars(q.favourites);
    if (!f) throw bad('favourites: an id is 1 to 200 characters, at most 100 of each');
    if (f.models || f.agents) next.favourites = f;
    else delete next.favourites;
  }
  // Round 27 (lane lists, Sam's 96): her order of the Inbox and Threads, as lumen-engine keeps it (`list_order.rs`).
  if (q.listOrders !== undefined) {
    const o = tidyOrders(q.listOrders);
    if (!o) throw bad('listOrders: a thread id is 1 to 200 characters, at most 2000 of each place');
    if (o.inbox || o.threads) next.listOrders = o;
    else delete next.listOrders;
  }
  // Round 28 (lane folders, Sam's 105): her folders, as lumen-engine keeps them (mock/folders.ts).
  if (q.threadFolders !== undefined) {
    const why = setFolders(next, q.threadFolders);
    if (why) throw bad(why);
  }
  foldersLeaveOrders(next);
  put(m, next);
  if (q.autoArchive || q.autoDone) void import('./filing').then((f) => f.due(m as never));
  return next;
}

function put(m: Inside, next: P.Settings) {
  const w = m.w;
  if (JSON.stringify(next) === JSON.stringify(settingsOf(w))) return;
  const self = w.machines.find((x) => x.self);
  w.hostName ??= self?.name;
  w.settings = next;
  const shown = next.machineName ?? w.hostName ?? '';
  if (self && self.name !== shown) {
    self.name = shown;
    m.emit('machines', { machines: w.machines });
  }
  m.emit('settings', { settings: next });
}

function busy(m: Inside, agentId: string) {
  for (const t of m.threads.values()) if (t.shell.agentId === agentId && (t.shell.run === 'working' || t.shell.run === 'waiting')) throw new EngineError('conflict', `${agentId} is working`);
}

function acpPut(m: Inside, q: P.Params<'acp.put'>) {
  const id = q.id.trim();
  if (!/^[A-Za-z0-9_-]{1,40}$/.test(id)) throw bad('id: 1 to 40 letters, digits, - or _');
  const command = q.command.trim();
  if (!command || !plain(command)) throw bad('command: a program on one line');
  if (q.env && Object.keys(q.env).some((k) => !/^[A-Za-z_][A-Za-z0-9_]*$/.test(k))) throw bad('env: names of letters, digits and _');
  const agentId = `acp:${id}`;
  busy(m, agentId);
  const w = m.w;
  const list = (w.acp ??= []);
  const had = list.find((a) => a.id === id);
  const name = q.name?.trim() || undefined;
  const bot = q.bot ?? had?.bot ?? false;
  const entry = { id, ...(name ? { name } : {}), command, arguments: q.arguments ?? [], env: q.env ?? had?.env ?? {}, ...(bot ? { bot: true } : {}) };
  if (had) list[list.indexOf(had)] = entry;
  else list.push(entry);
  // In the mock a command found on the path is one whose name has no "missing" in it.
  const a = agent(agentId, name ?? id, 'AC', [], { installed: !/missing|no-such/.test(command), version: undefined, access: { plan: 'unknown', acceptEdits: 'unknown', auto: 'unknown', fullAccess: 'unasked' }, can: ['files', 'plan'], ...(bot ? { bot: true } : {}) });
  delete a.version;
  const k = w.agents.findIndex((x) => x.id === agentId);
  if (k >= 0) w.agents[k] = a;
  else {
    const f = w.agents.findIndex((x) => x.id === 'fake');
    w.agents.splice(f >= 0 ? f : w.agents.length, 0, a);
  }
  m.emit('agents', { agents: w.agents });
  if (!w.usage.some((u) => u.agentId === agentId)) {
    w.usage.push({ agentId, readable: false, windows: [] });
    m.emit('usage', { usage: w.usage });
  }
  return { agent: a };
}

function acpRemove(m: Inside, raw: string) {
  const id = raw.replace(/^acp:/, '');
  const agentId = `acp:${id}`;
  busy(m, agentId);
  const w = m.w;
  const k = (w.acp ?? []).findIndex((a) => a.id === id);
  if (k < 0) throw new EngineError('not-found', `no ACP agent ${id}`);
  w.acp!.splice(k, 1);
  w.agents = w.agents.filter((a) => a.id !== agentId);
  m.emit('agents', { agents: w.agents });
  if (w.usage.some((u) => u.agentId === agentId)) {
    w.usage = w.usage.filter((u) => u.agentId !== agentId);
    m.emit('usage', { usage: w.usage });
  }
  const next: P.Settings = JSON.parse(JSON.stringify(settingsOf(w)));
  if (next.defaultAgent === agentId) delete next.defaultAgent;
  delete next.defaultModels[agentId];
  delete next.defaultEfforts[agentId];
  put(m, next);
}

// ---------- r11-more: several of one agent ----------
const CONFIG_VARS: Record<string, string[]> = {
  claude: ['CLAUDE_CONFIG_DIR'],
  codex: ['CODEX_HOME'],
  cursor: ['CURSOR_CONFIG_DIR'],
  opencode: ['XDG_CONFIG_HOME', 'XDG_DATA_HOME'],
  muse: ['XDG_CONFIG_HOME'],
  antigravity: ['HOME'],
  pi: ['PI_CODING_AGENT_DIR'],
  fake: ['LUMEN_NEXT_INSTANCE_HOME'],
};
const BASES = ['claude', 'codex', 'cursor', 'opencode', 'antigravity', 'muse', 'pi', 'fake'];
type Inst = P.AgentInstance;
function instancesOf(w: World): Inst[] {
  return (w.instances ??= []);
}
function ownId(base: string, name: string, baseName: string, taken: string[]) {
  let rest = name.toLowerCase();
  if (rest.startsWith(baseName.toLowerCase())) rest = rest.slice(baseName.length);
  let s = rest.replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 32) || '2';
  let id = `${base}~${s}`;
  for (let n = 2; taken.includes(id); n++) id = `${base}~${s}-${n}`;
  return id;
}
function instancePut(m: Inside, q: P.Params<'instance.put'>) {
  const w = m.w;
  const name = (q.name ?? '').trim();
  if (!name || [...name].length > 64 || !plain(name)) throw bad('name: 1 to 64 characters on one line');
  const whole = (v: string) => /^(\/|[A-Za-z]:\\)/.test(v);
  if (q.home && !whole(q.home)) throw bad('home: a whole path to a folder');
  if (q.program && !whole(q.program)) throw bad('program: a whole path to a program');
  const list = instancesOf(w);
  let inst: Inst;
  if (q.id) {
    const was = list.find((x) => x.id === q.id);
    if (!was) throw new EngineError('not-found', `no instance ${q.id}`);
    busy(m, q.id);
    inst = { ...was, name, ...(q.home !== undefined ? { home: q.home || `/Users/you/Library/Application Support/LumenNext/instances/${was.id.replace('~', '-')}` } : {}) };
    if (q.program !== undefined) {
      if (q.program) inst.program = q.program;
      else delete inst.program;
    }
  } else {
    const base = q.base ?? '';
    const b = w.agents.find((a) => a.id === base);
    if (!BASES.includes(base) || !b) throw bad(`base: ${base} can't have another instance here`);
    const id = ownId(base, name, b.name, [...list.map((x) => x.id), ...w.agents.map((a) => a.id)]);
    inst = { id, base, name, home: q.home || `/Users/you/Library/Application Support/LumenNext/instances/${id.replace('~', '-')}`, env: CONFIG_VARS[base] ?? [], ...(q.program ? { program: q.program } : {}) };
  }
  const k = list.findIndex((x) => x.id === inst.id);
  if (k >= 0) list[k] = inst;
  else list.push(inst);
  const b = w.agents.find((a) => a.id === inst.base)!;
  // A new instance is not signed in until it signs in on its own (the mock's other instances keep their state).
  // r12-settings: as lumen-engine does, a new one is "checking" until its own look ends; it never shows its base's
  // sign-in or plan meanwhile.
  const had = w.agents.find((a) => a.id === inst.id);
  const a: P.Agent = { ...JSON.parse(JSON.stringify(b)), id: inst.id, name: inst.name, base: inst.base, tint: had?.tint ?? tintFor(w, inst.base), ...(had ? { problem: had.problem, signIn: had.signIn, plan: had.plan, checking: had.checking } : { problem: undefined, signIn: undefined, plan: undefined, checking: true }) };
  if (!a.problem) delete a.problem;
  if (!a.signIn) delete a.signIn;
  if (!a.plan) delete a.plan;
  if (!a.checking) delete a.checking;
  if (a.checking && !had) {
    m.later(() => {
      const i = w.agents.findIndex((x) => x.id === inst.id && x.checking);
      if (i < 0) return;
      const looked: P.Agent = { ...w.agents[i], ...(inst.base === 'fake' ? {} : { problem: 'not-signed-in' as const }) };
      delete looked.checking;
      w.agents[i] = looked;
      m.emit('agents', { agents: w.agents });
    }, m.opts.still ? 600 : 1200);
  }
  const at = w.agents.findIndex((x) => x.id === inst.id);
  if (at >= 0) w.agents[at] = a;
  else {
    let i = -1;
    w.agents.forEach((x, j) => (x.id.split('~')[0] === inst.base ? (i = j) : 0));
    w.agents.splice(i + 1, 0, a);
  }
  m.emit('agents', { agents: w.agents });
  if (!w.usage.some((u) => u.agentId === inst.id)) {
    w.usage.push({ agentId: inst.id, readable: false, windows: [] });
    m.emit('usage', { usage: w.usage });
  }
  return { instance: inst, agent: a };
}
/** r12-activity, as the engine (agents/instance.rs `fill_tints`): the first of the four tints no other instance of
 *  the agent wears, or the one fewest wear. */
export function tintFor(w: { agents: P.Agent[] }, base: string): number {
  const worn = [0, 0, 0, 0];
  for (const a of w.agents) if (a.base === base && a.tint !== undefined && a.tint < 4) worn[a.tint]++;
  return worn.indexOf(Math.min(...worn));
}
function instanceRemove(m: Inside, id: string) {
  if (!id.includes('~')) throw bad(`${id} is an agent's first instance, which stays`);
  busy(m, id);
  const w = m.w;
  const list = instancesOf(w);
  const k = list.findIndex((x) => x.id === id);
  if (k < 0) throw new EngineError('not-found', `no instance ${id}`);
  list.splice(k, 1);
  w.agents = w.agents.filter((a) => a.id !== id);
  m.emit('agents', { agents: w.agents });
  if (w.usage.some((u) => u.agentId === id)) {
    w.usage = w.usage.filter((u) => u.agentId !== id);
    m.emit('usage', { usage: w.usage });
  }
  const next: P.Settings = JSON.parse(JSON.stringify(settingsOf(w)));
  if (next.defaultAgent === id) delete next.defaultAgent;
  delete next.defaultModels[id];
  delete next.defaultEfforts[id];
  put(m, next);
}

/** r23-dictionary: trimmed, a word given twice kept once with the sounds of both; one wrong entry changes nothing. */
export function dictionary(given: P.DictWord[]): P.DictWord[] {
  const text = (what: string, s: unknown) => {
    const raw = typeof s === 'string' ? s.trim() : '';
    const t = raw.split(/\s+/).join(' ');
    if (!t || [...raw].length > 60 || !plain(raw)) throw bad(`dictionary: a ${what} is 1 to 60 characters on one line`);
    return t;
  };
  const out: P.DictWord[] = [];
  for (const g of given) {
    const word = text('word', g.word);
    let e = out.find((o) => o.word.toLowerCase() === word.toLowerCase());
    if (!e) out.push((e = { word }));
    for (const x of g.sounds ?? []) {
      const s = text('sound', x);
      const have = e.sounds ?? [];
      if (s.toLowerCase() !== e.word.toLowerCase() && !have.some((h) => h.toLowerCase() === s.toLowerCase())) e.sounds = [...have, s];
    }
    if ((e.sounds?.length ?? 0) > 5) throw bad('dictionary: at most 5 sounds for a word');
  }
  if (out.length > 300) throw bad('dictionary: at most 300 words');
  return out;
}
