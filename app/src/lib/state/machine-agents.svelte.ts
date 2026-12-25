// Round 22 (lane usage; Sam: "no Install on <computer>… offer: an agent the chosen computer lacks is simply not
// shown"): every picker of agents (New thread, the message box's agent and model menu, @, a side chat, the thread
// menu's "Ask another agent", the Agents filter) offers only the agents the chosen computer has. The chosen computer
// is the thread's, or New thread's (its project's computer, or the one picked with No project); this engine's own
// agents for this computer, and what `set.machine` answers for another of the set (SET.md), loaded on demand and
// refreshed when opening the model menu or checking a provider. Nothing here offers to install.
import { SvelteMap } from 'svelte/reactivity';
import type { Agent } from '../protocol/types';
import type { App } from './app.svelte';
import { keepsDemo, realAgents } from './demo-agent';

/** The agents a picker offers from a computer's list: installed there and able to run there (Muse is "not here" on
 *  Windows). One that needs a sign-in stays: choosing it opens the sign-in, as before. */
export function offered(list: Agent[]): Agent[] {
  return list.filter((a) => a.installed && a.problem !== 'not-here');
}

/** Another computer's agents, as it answered `set.machine`. */
// Never share cached providers between accounts or engines in the same webview.
function catalogues() {
  return new WeakMap<App, { theirs: SvelteMap<string, Agent[]>; asking: Set<string> }>();
}
let stores = catalogues();
function cache(app: App) {
  let found = stores.get(app);
  if (!found) {
    found = { theirs: new SvelteMap<string, Agent[]>(), asking: new Set<string>() };
    stores.set(app, found);
  }
  return found;
}

// Keep the picker responsive while the selected provider answers. The engine
// publishes local changes as agents events, but a peer only returns a snapshot.
let lookups = new WeakMap<App, Map<string, { at: number; pending?: Promise<boolean> }>>();

export function acceptMachineAgents(app: App, id: string, agents: Agent[]) {
  cache(app).theirs.set(id, realAgents(agents, keepsDemo(app)));
}

export function refreshModels(app: App, machineId: string | undefined, agentId: string, force = false): Promise<boolean> {
  const machine = app.machine(machineId);
  const remote = machine && !machine.self;
  const id = machineId ?? app.info?.machineId ?? app.machines.find((m) => m.self)?.id;
  if (!id || (machineId && !machine) || (remote && !machine.online)) return Promise.resolve(false);
  let checks = lookups.get(app);
  if (!checks) lookups.set(app, (checks = new Map()));
  const held = cache(app);
  const previous = held.theirs.get(id);
  const key = JSON.stringify([id, agentId]);
  const last = checks.get(key);
  if (last?.pending) return last.pending;
  const probe = force || !last || Date.now() - last.at >= 60_000;
  if (!probe && !remote) return Promise.resolve(true);
  const check: { at: number; pending?: Promise<boolean> } = { at: last?.at ?? 0 };
  checks.set(key, check);
  check.pending = app.engine.call('set.machine', { machineId: id, ...(probe ? { refreshAgent: agentId } : {}) }).then(
    (reply) => {
      if (reply.cached) return false;
      if (remote && app.machine(id)?.online && cache(app) === held) {
        const current = held.theirs.get(id);
        // Overlapping probes can finish out of order. Only replace the queried
        // provider if another provider's response has already landed.
        if (current && current !== previous) {
          const next = reply.agents.find(a => a.id === agentId);
          if (next && probe) acceptMachineAgents(app, id, current.some(a => a.id === agentId)
            ? current.map(a => a.id === agentId ? next : a) : [...current, next]);
        } else acceptMachineAgents(app, id, reply.agents);
      }
      if (probe) check.at = Date.now();
      return true;
    },
    () => false,
  ).finally(() => { check.pending = undefined; });
  return check.pending;
}

/** The computer a thread or New thread runs on; undefined for this engine's own. */
export function newThreadMachine(app: App): string | undefined {
  const n = app.newThread;
  return app.project(n?.projectId)?.machineId ?? n?.machineId;
}

/** Every agent on that computer (installed or not), or null while another computer's list is not known yet. */
export function agentsOn(app: App, machineId: string | undefined): Agent[] | null {
  const m = machineId ? app.machine(machineId) : undefined;
  if (!m || m.self) return app.agents;
  const { theirs, asking } = cache(app);
  const have = theirs.get(m.id);
  if (have) return have;
  if (m.online && !asking.has(m.id)) {
    asking.add(m.id);
    // Asked outside the reading effect, so the answer lands as a change of its own.
    queueMicrotask(() =>
      app.engine.call('set.machine', { machineId: m.id }).then(
        (r) => {
          asking.delete(m.id);
          if (!theirs.has(m.id)) acceptMachineAgents(app, m.id, r.agents);
        },
        () => asking.delete(m.id),
      ),
    );
  }
  return null;
}

/** The agents a picker offers for that computer. While another computer's list is still being asked for (or it is
 *  offline and never answered), only the agent already chosen, so a picker never offers one that isn't there. */
export function offeredOn(app: App, machineId: string | undefined, chosen?: string): Agent[] {
  const list = agentsOn(app, machineId);
  if (list) return offered(list);
  const a = chosen ? app.agent(chosen) : undefined;
  return a ? [a] : [];
}

/** For tests: forget what was asked. */
export function forgetTheirs() {
  stores = catalogues();
  lookups = new WeakMap();
}

/** The agent a picker falls back to on that computer: her default where it has it and it is ready, else the first
 *  ready one (not a bot), else the first it has. Undefined while the list is not known or it has none. */
export function fallbackAgent(list: Agent[] | null, preferred: string | undefined): Agent | undefined {
  if (!list) return undefined;
  const here = offered(list);
  const ready = (a: Agent) => !a.problem && !a.bot;
  return here.find((a) => a.id === preferred && ready(a)) ?? here.find(ready) ?? here[0];
}

/** New thread's agent, kept to one its computer has: when the project (or the computer picked) moves it to a computer
 *  without that agent, it becomes her default there (or the first ready one). Run from an effect while New thread
 *  shows; does nothing while the computer's list is not known. */
export function fitNewThread(app: App) {
  const n = app.newThread;
  if (!n) return;
  const list = agentsOn(app, newThreadMachine(app));
  if (!list || offered(list).some((a) => a.id === n.agentId)) return;
  const a = fallbackAgent(list, app.settings?.defaultAgent);
  if (a && a.id !== n.agentId) app.newThread = { ...n, agentId: a.id, model: undefined, effort: undefined, ...app.startsWith(a.id, a) };
}

/** The agents any of her computers has, for a filter over threads from every computer: this one's, then each other
 *  computer's it has heard (asked as their pickers are). */
export function agentsAnywhere(app: App): Agent[] {
  const out = new Map<string, Agent>();
  for (const a of offered(app.agents)) out.set(a.id, a);
  for (const m of app.machines) {
    if (m.self) continue;
    for (const a of offered(agentsOn(app, m.id) ?? [])) if (!out.has(a.id)) out.set(a.id, a);
  }
  return [...out.values()];
}
