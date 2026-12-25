// R22 (Agents per computer, the update key) in the MockEngine: this computer's agents carry the `updates` lane's
// fields (`latest`, `canUpdate`, `autoUpdate`), and every other computer of the stand-in set answers the calls passed
// on to it by `machineId` (SET.md, "One door"): its agents (`set.machine`, or as it last said them when offline), its
// settings, Lumen's own update state there, and its agents' updates, whose job events come back named with its
// machine id as the engine names them. `?agents=busy` gives the set twenty computers, one failed update and more.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';
import { AGENTS } from './demo';
import { DEFAULT_SETTINGS } from './settings';

interface Inside {
  w: World;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  later(fn: () => void, ms: number): unknown;
}
type X = P.Agent & { latest?: string; canUpdate?: boolean; autoUpdate?: boolean };
interface Other {
  agents: X[];
  settings: P.Settings;
  update: P.UpdateState;
  jobs: P.AgentJob[];
  seenAt: number;
}
interface R22World {
  r22?: Record<string, Other>;
  r22Self?: boolean;
}

const asked = () => (typeof location !== 'undefined' ? new URLSearchParams(location.search).get('agents') : null);
const busy = () => asked() === 'busy';

/** The versions and the newest of each: Claude Code and Codex behind, Muse behind but not updatable from Lumen. */
const VERSIONS: Record<string, [string, string, boolean]> = {
  claude: ['2.1.4', '2.1.9', true],
  codex: ['0.64.0', '0.66.1', true],
  opencode: ['2.2.6', '2.2.6', true],
  cursor: ['1.0.0', '1.0.0', true],
  muse: ['1.4.2', '1.5.0', false],
  'acp:lumi': ['1.0.0', '1.0.0', false],
  antigravity: ['', '0.9.3', true],
};
function versioned(a: P.Agent, shift = 0): X {
  const v = VERSIONS[a.id];
  if (!v) return a;
  const [now, latest, can] = v;
  const at = shift && now ? now.replace(/\d+$/, (d) => String(Math.max(0, Number(d) - shift))) : now;
  return { ...a, ...(a.installed && at ? { version: at } : {}), latest, canUpdate: can, autoUpdate: a.id === 'claude' };
}

/** This computer's agents, with the newest versions known (once a world). */
export function decorateSelf(w: World) {
  const x = w as World & R22World;
  if (x.r22Self) return;
  x.r22Self = true;
  // Only when the page asks (`?agents=updates` or `busy`): `latest`, `canUpdate` and `autoUpdate` are the `updates`
  // lane's fields, not yet in this branch's schema, and the default demo's snapshot is checked strictly against it.
  if (!asked()) return;
  w.agents = w.agents.map((a) => versioned(a));
  // `?agents=busy`: twenty computers, as her set may be (a server and a cloud server among them).
  if (busy() && w.machines.length < 20) {
    const names = ['lab-thinkpad', 'studio-mac', 'hetzner-fsn1-agents', 'lumen-vs5was', 'pi-shelf', 'travel-air', 'render-box', 'office-pc', 'nas-ubuntu', 'mom-laptop', 'gpu-tower', 'ci-runner-2', 'old-imac', 'kitchen-nuc', 'tablet-dock', 'vps-ams3', 'win-test-vm'];
    names.forEach((name, i) => w.machines.push({ id: `m-r22-${i}`, name, os: /hetzner|vs5was|nas|pi-|vps|ci-/.test(name) ? 'linux' : /pc|win|tower|nuc|render/.test(name) ? 'windows' : 'mac', online: i % 6 !== 5, self: false }));
  }
}

const UP = (version: string, offer?: string, carrier: P.UpdateCarrier = 'app', failed?: string): P.UpdateState => ({
  setUp: true,
  carrier,
  version,
  build: 9,
  auto: true,
  first: false,
  phase: failed ? 'failed' : offer && carrier === 'app' ? 'ready' : 'idle',
  ...(offer ? { offer: { version: offer, build: 10, notes: 'Agents per computer.', size: 90_000_000 } } : {}),
  ...(failed ? { error: failed } : {}),
});

function others(w: World): Record<string, Other> {
  const x = w as World & R22World;
  if (x.r22) return x.r22;
  const out: Record<string, Other> = {};
  w.machines.forEach((m, i) => {
    if (m.self) return;
    const base = AGENTS().filter((a) => a.id !== 'fake');
    // Each computer has a few of them, some behind.
    const keep = m.os === 'linux' ? ['claude', 'codex', 'opencode', 'acp:lumi'] : ['claude', 'codex', 'cursor', 'muse', 'opencode'];
    const agents = base.map((a) => ({ ...a, installed: keep.includes(a.id) && a.installed })).map((a) => versioned(a, i % 4 === 1 ? 1 : 0));
    // Cursor is signed in on most of them; Codex is signed out on one in five.
    for (const a of agents) if (a.id === 'cursor' && i % 5 !== 3) delete a.problem;
    if (i % 5 === 2) {
      const c = agents.find((a) => a.id === 'codex');
      if (c) c.problem = 'not-signed-in';
    }
    const lone = m.os === 'linux';
    const update = lone ? (i % 2 ? UP('31', '32', 'engine') : UP('32', undefined, 'engine')) : i % 3 === 1 ? UP('1.0.9', '1.1.0') : UP('1.1.0');
    const jobs: P.AgentJob[] = [];
    if (i === 1 && busy()) {
      jobs.push({ id: `aj-fail-${m.id}`, agentId: 'codex', kind: 'update', state: 'failed', startedAt: Date.now() - 600_000, endedAt: Date.now() - 590_000, steps: [{ id: 'update', title: 'Update Codex', command: 'npm i -g @openai/codex@latest', state: 'failed', output: ['npm error code EACCES', "npm error syscall mkdir"], exitCode: 243 }], words: "couldn't write to its folder", machineId: m.id });
    }
    out[m.id] = { agents, settings: DEFAULT_SETTINGS(), update, jobs, seenAt: Date.now() - (i + 2) * 3_600_000 };
  });
  return (x.r22 = out);
}

/** The methods this module answers for another computer. */
const THERE = new Set<string>(['set.machine', 'update.get', 'update.set', 'update.check', 'update.apply', 'settings.get', 'settings.set', 'agents.refresh', 'agent.checkLatest', 'agent.autoUpdate', 'agent.jobs', 'agent.update', 'agent.install', 'agent.signIn', 'agent.plan', 'agent.env', 'agent.envSet', 'agent.stop', 'instance.put', 'instance.remove', 'acp.put', 'acp.remove']);

/** Is this call for another computer of the stand-in set? */
export function forOther(w: World, method: string, p: Record<string, unknown>) {
  const id = p.machineId;
  return typeof id === 'string' && THERE.has(method) && w.machines.some((m) => m.id === id && !m.self);
}

export function there(m: Inside, method: string, p: Record<string, unknown>): unknown {
  const w = m.w;
  const id = String(p.machineId);
  const machine = w.machines.find((x) => x.id === id)!;
  const o = others(w)[id];
  if (!machine.online) {
    if (method === 'set.machine') return { agents: o.agents, cached: true, seenAt: o.seenAt };
    throw new EngineError('unavailable', `${machine.name} can't be reached now (offline). Nothing was sent to it; try again when it is back.`);
  }
  const agent = () => {
    const a = o.agents.find((x) => x.id === p.agentId);
    if (!a) throw new EngineError('not-found', `no agent ${String(p.agentId)}`);
    return a;
  };
  const job = (kind: P.AgentJobKind, a: X, words: string, after?: string) => {
    const j: P.AgentJob = { id: `aj-${id}-${a.id}-${Date.now()}`, agentId: a.id, kind, state: 'working', startedAt: Date.now(), steps: [{ id: kind, title: kind === 'update' ? `Update ${a.name}` : kind === 'install' ? `Install ${a.name}` : `Sign in to ${a.name}`, state: 'working', output: ['Checking for updates...'] }], ...(kind === 'update' ? { before: a.version } : {}), machineId: id };
    o.jobs = [...o.jobs.filter((x) => x.agentId !== a.id), j];
    m.emit('agent.job', { job: structuredClone(j) });
    m.later(() => {
      const done: P.AgentJob = { ...j, state: 'done', endedAt: Date.now(), steps: [{ ...j.steps[0], state: 'done', exitCode: 0, output: ['Checking for updates...', words] }], words, ...(after ? { after } : {}) };
      if (after) {
        a.version = after;
        a.installed = true;
      }
      if (kind === 'signIn') delete a.problem;
      o.jobs = [...o.jobs.filter((x) => x.id !== j.id), done];
      m.emit('agent.job', { job: structuredClone(done) });
    }, 900);
    return { job: structuredClone(j) };
  };
  switch (method) {
    case 'set.machine':
      return { agents: structuredClone(o.agents) };
    case 'update.get':
      return o.update;
    case 'update.set': {
      if (p.restart && o.update.carrier !== 'app') throw new EngineError('bad-request', 'a lone engine installs its update with update.apply');
      if (p.restart && o.update.offer) {
        const offer = o.update.offer;
        o.update = { ...o.update, restartAsked: Date.now(), phase: 'installing', error: undefined };
        m.later(() => (o.update = { ...o.update, version: offer.version, build: offer.build, restartAsked: undefined, offer: undefined, phase: 'idle' }), 900);
      }
      return o.update;
    }
    case 'update.check':
      o.update = { ...o.update, checkedAt: Date.now(), phase: o.update.offer && o.update.carrier === 'app' ? 'ready' : 'idle', error: undefined };
      return o.update;
    case 'update.apply': {
      const offer = o.update.offer;
      if (!offer) throw new EngineError('not-found', 'no update to install');
      o.update = { ...o.update, phase: 'installing' };
      m.later(() => (o.update = { ...o.update, version: offer.version, build: offer.build, offer: undefined, phase: 'idle' }), 900);
      return o.update;
    }
    case 'settings.get':
      return { settings: o.settings, about: { version: '0.1.0-mock', protocol: 1, os: machine.os, arch: 'x86_64', hostName: machine.name, startedAt: Date.now() - 7_200_000, pid: 5150 }, acp: [], instances: [] };
    case 'settings.set': {
      const q = p as P.SettingsSetParams;
      o.settings = { ...o.settings, defaultModels: { ...o.settings.defaultModels, ...(q.defaultModels ?? {}) }, defaultEfforts: { ...o.settings.defaultEfforts, ...(q.defaultEfforts ?? {}) } };
      for (const k of Object.keys(o.settings.defaultModels)) if (!o.settings.defaultModels[k]) delete o.settings.defaultModels[k];
      for (const k of Object.keys(o.settings.defaultEfforts)) if (!o.settings.defaultEfforts[k]) delete o.settings.defaultEfforts[k];
      return { settings: o.settings };
    }
    case 'agents.refresh':
    case 'agent.checkLatest':
    case 'agent.stop':
    case 'instance.put':
    case 'instance.remove':
    case 'acp.remove':
      return {};
    case 'acp.put':
      throw new EngineError('bad-request', 'not in the demo');
    case 'agent.autoUpdate': {
      const a = o.agents.find((x) => x.id === p.id);
      if (a) a.autoUpdate = !!p.on;
      return {};
    }
    case 'agent.jobs':
      return { jobs: structuredClone(o.jobs) };
    case 'agent.update': {
      const a = agent();
      const to = a.latest ?? a.version ?? '1.0.0';
      return job('update', a, `Updated ${a.name} from ${a.version} to ${to}.`, to);
    }
    case 'agent.install': {
      const a = agent();
      return job('install', a, `${a.name} ${a.latest ?? '1.0.0'} is installed on ${machine.name}.`, a.latest ?? '1.0.0');
    }
    case 'agent.signIn':
      return job('signIn', agent(), 'Signed in.');
    case 'agent.plan':
      return { agentId: String(p.agentId), machine: machine.name, lookedFor: [String(p.agentId)], lookedIn: [] };
    case 'agent.env':
      return { agentId: String(p.agentId), values: [], store: 'keystore' };
    case 'agent.envSet':
      return { agentId: String(p.agentId), values: [], store: 'keystore' };
  }
  throw new EngineError('bad-request', `${method} is not in the demo`);
}
