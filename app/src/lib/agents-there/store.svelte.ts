// R22 (Agents per computer, and the update key): what this app knows of each computer's agents and of Lumen's own
// update there. This computer's come from the app's own state (`app.agents`, `app.settings`, `ups(app)`); another
// computer's are asked through the engine this app talks to, which passes the call on by its `machineId` (SET.md,
// "One door"): `set.machine` (its agents, or as it last said them when it can't be reached), `update.get`, and on its
// edit page `settings.get`. A job that ends there reads its list again.
import { untrack } from 'svelte';
import { acceptMachineAgents } from '../state/machine-agents.svelte';
import type * as P from '../protocol/types';
import type { App } from '../state/app.svelte';
import { agentJobs, jobEnded, jobKey, onAgentJob } from '../state/agent-jobs.svelte';
import { download, lostReply, readNow, restart, updateError, ups } from '../state/updates.svelte';
import { WU } from '../words-updates';
import { detectOs } from '../platform';
import { counts, updateAllOrder, updatesOf, type MachineAgents, type UpdGroup, type UpdItem } from './rules';

export interface There {
  agents: P.Agent[];
  cached: boolean;
  seenAt?: number;
  update?: P.UpdateState | null;
  settings?: P.Settings;
  acp?: P.AcpAgent[];
  instances?: P.AgentInstance[];
  /** When it was read. */
  at: number;
  failed?: string;
}

class Store {
  by = $state<Record<string, There>>({});
  loading = $state<Record<string, boolean>>({});
  // A job can end while an earlier read is still in flight. Don't lose the final refresh.
  again = new Map<string, boolean>();
  applying = $state(false);
  verifying = $state<Record<string, { build: number; status: string; timedOut?: boolean }>>({});
  hooked = false;
}
const stores = new WeakMap<App, Store>();
export function there(app: App): Store {
  let s = stores.get(app);
  if (!s) stores.set(app, (s = new Store()));
  if (!s.hooked) {
    s.hooked = true;
    const st = s;
    jobEnded.on = (job) => {
      if (job.machineId) void load(app, job.machineId, !!st.by[job.machineId]?.settings);
      else void app.engine.call('agents.refresh', {}).catch(() => {});
    };
  }
  return s;
}

/** The computers of the set, this one first; a computer in no set is the list alone. */
export function machinesOf(app: App): P.Machine[] {
  if (app.machines.some((m) => m.self)) return [...app.machines.filter((m) => m.self), ...app.machines.filter((m) => !m.self)];
  return [{ id: app.info?.machineId ?? 'here', name: app.machineName || 'This computer', os: detectOs(), online: true, self: true }, ...app.machines];
}
export const selfId = (app: App) => machinesOf(app)[0]?.id;
/** The machine id to send, or nothing for the computer this app talks to. */
export const onId = (app: App, machineId: string | undefined) => (machineId && machineId !== selfId(app) ? machineId : undefined);

/** A method on a computer of the set: on this one as it is, on another with its `machineId` (passed on there). */
export function callOn<M extends P.Method>(app: App, machineId: string | undefined, method: M, params: P.Params<M>): Promise<P.Reply<M>> {
  const id = onId(app, machineId);
  return app.engine.call(method, (id ? { ...params, machineId: id } : params) as P.Params<M>);
}

/** Reads another computer's agents and update state (and its settings, for its edit page). Called from effects: what
 *  it reads is never tracked, so its own writes don't start it again. */
export function load(app: App, machineId: string, settings = false): Promise<void> {
  return untrack(() => loadNow(app, machineId, settings));
}
async function loadNow(app: App, machineId: string, settings: boolean) {
  const s = there(app);
  if (!onId(app, machineId)) return;
  if (s.loading[machineId]) {
    s.again.set(machineId, settings || !!s.again.get(machineId));
    return;
  }
  s.loading[machineId] = true;
  try {
    const m = await app.engine.call('set.machine', { machineId });
    if (!m.cached) acceptMachineAgents(app, machineId, m.agents);
    const was = s.by[machineId];
    const next: There = { ...(was ?? {}), agents: m.agents, cached: !!m.cached, ...(m.seenAt ? { seenAt: m.seenAt } : {}), at: Date.now(), failed: undefined };
    if (!m.cached && app.has('updates')) next.update = await callOn(app, machineId, 'update.get', {}).catch(() => null);
    if (!m.cached && settings) {
      try {
        const r = await callOn(app, machineId, 'settings.get', {});
        next.settings = r.settings;
        next.acp = r.acp ?? [];
        next.instances = r.instances ?? [];
      } catch {
        /* the page says it could not read them */
      }
    }
    s.by = { ...s.by, [machineId]: next };
  } catch (e) {
    const was = s.by[machineId];
    s.by = { ...s.by, [machineId]: { agents: was?.agents ?? [], cached: true, at: Date.now(), failed: e instanceof Error ? e.message : String(e) } };
  } finally {
    s.loading[machineId] = false;
    const again = s.again.get(machineId);
    if (again !== undefined) {
      s.again.delete(machineId);
      await loadNow(app, machineId, again);
    }
  }
}

/** Every other computer that can be reached, read again (the update key; at most once a minute each unless `now`). */
export function loadAll(app: App, now = false) {
  untrack(() => loadAllNow(app, now));
}
function loadAllNow(app: App, now: boolean) {
  const s = there(app);
  for (const m of app.machines) {
    if (m.self || !m.online) continue;
    const at = s.by[m.id]?.at ?? 0;
    if (now || s.by[m.id]?.cached || Date.now() - at > 60_000) void load(app, m.id);
  }
}

// The sync snapshot omits update offers and setup jobs. Recover missed events without
// repeating an install, including jobs started on another machine before the phone slept.
export function refreshUpdates(app: App) {
  if (app.guest) return;
  if (app.has('updates')) readNow(app);
  const store = stores.get(app);
  if (store) {
    for (const m of app.machines) {
      if (!m.self && m.online && store.by[m.id]) void load(app, m.id);
    }
  }
  const active = new Set([...agentJobs.values()].filter(j => j.kind === 'update' && j.state === 'working').map(j => j.machineId));
  for (const id of active) void reconcileJobs(app, id);
}

async function reconcileJobs(app: App, id?: string) {
  const primary = selfId(app);
  const pending = [...agentJobs.entries()].filter(([, j]) => j.machineId === id && j.kind === 'update' && j.state === 'working');
  try {
    const { jobs } = await callOn(app, id, 'agent.jobs', {});
    if (primary !== selfId(app)) return;
    for (const job of jobs) {
      if (job.kind === 'update') onAgentJob(id ? { ...job, machineId: id } : job);
    }
    // A restarted engine has no record of the old job. Drop the spinner, never infer success.
    for (const [key, job] of pending) {
      if (agentJobs.get(key) === job && !jobs.some(j => j.id === job.id)) {
        agentJobs.delete(key);
        if (id) void load(app, id);
        else void app.engine.call('agents.refresh', {}).catch(() => {});
      }
    }
  } catch { /* An offline peer can be checked again on reconnect. */ }
}

/** What the update key and the Agents view know of each computer, this one from the app's own state. */
export function machineAgents(app: App): Record<string, MachineAgents> {
  const s = there(app);
  const out: Record<string, MachineAgents> = {};
  for (const m of machinesOf(app)) {
    if (m.self) out[m.id] = { agents: app.agents, update: app.has('updates') ? ups(app).s : null };
    else if (s.by[m.id]) out[m.id] = { agents: s.by[m.id].agents, update: s.by[m.id].update, cached: s.by[m.id].cached || !m.online };
  }
  return out;
}

/** An agent's latest job on a computer. */
export const jobOn = (app: App, machineId: string, agentId: string) => agentJobs.get(jobKey(onId(app, machineId), agentId));

export function allUpdates(app: App) {
  const groups = updatesOf(machinesOf(app), machineAgents(app), (m, a) => jobOn(app, m, a));
  return { groups, ...counts(groups) };
}

// The update request returns before installation. Follow the targeted computer even
// across a disconnect, a closed popover or a paused app, without re-sending the install.
export async function verifyUpdate(app: App, id: string, build: number, downloadOnly = false) {
  const store = there(app);
  store.verifying[id] = { build, status: WU.confirming(build) };
  const attempt = store.verifying[id];
  const primary = selfId(app);
  for (let i = 0; i < 90; i++) {
    await new Promise(resolve => setTimeout(resolve, 2000));
    if (store.verifying[id] !== attempt || selfId(app) !== primary) return;
    try {
      const u = await callOn(app, id, 'update.get', {});
      if (store.verifying[id] !== attempt || selfId(app) !== primary) return;
      if (id === primary) ups(app).s = u;
      else store.by[id] = { ...store.by[id], agents: store.by[id]?.agents ?? [], update: u, cached: false, at: Date.now() };
      if (u.build >= build) {
        attempt.status = WU.confirmed(u.build);
        return;
      }
      if (u.error || u.phase === 'failed' || u.wentBack?.from === build) {
        attempt.status = u.error || WU.unconfirmed(build);
        return;
      }
      if (downloadOnly && !u.restartAsked && !['checking','downloading','installing'].includes(u.phase)) {
        delete store.verifying[id];
        return;
      }
      attempt.status = u.restartAsked || ['installing','downloading','ready'].includes(u.phase) ? '' : WU.confirming(build);
    } catch {
      attempt.status = WU.confirming(build);
    }
  }
  attempt.status = WU.unconfirmed(build);
  attempt.timedOut = true;
}

/** One update: an agent's own updater there; Lumen Server installs between turns; Lumen on this computer downloads
 *  and restarts once its turns end; on another computer its app is asked to (`update.set {restart}`). A failure's
 *  Try again uses the offer if still available. */
export async function applyUpdate(app: App, item: UpdItem) {
  if (app.guest) return;
  const other = onId(app, item.machineId);
  try {
    if (item.kind === 'agent' && item.agentId) {
      const r = await callOn(app, item.machineId, 'agent.update', { agentId: item.agentId });
      onAgentJob(other && !r.job.machineId ? { ...r.job, machineId: other } : r.job);
      return r.job;
    } else if (item.failed && !item.toBuild) {
      const u = await callOn(app, item.machineId, 'update.check', {});
      if (other) there(app).by = { ...there(app).by, [other]: { ...there(app).by[other], update: u } };
      else ups(app).s = u;
    } else if (item.kind === 'engine' || other || app.client) {
      const before = other ? there(app).by[other]?.update : ups(app).s;
      const u = item.kind === 'engine'
        ? await callOn(app, item.machineId, 'update.apply', {})
        : await callOn(app, item.machineId, 'update.set', { restart: true });
      if (other) {
        const store = there(app);
        store.by[other] = { ...store.by[other], agents: store.by[other]?.agents ?? [], update: u, cached: false, at: Date.now() };
      } else if (ups(app).s === before) ups(app).s = u;
      if (item.toBuild && (other || app.client)) void verifyUpdate(app, item.machineId, item.toBuild);
    } else {
      if (ups(app).s?.phase !== 'ready') await download(app);
      await restart(app, 'whenDone');
    }
  } catch (e) {
    // A fast restart can tear down the link before the reply reaches the phone.
    // Verify the actual build instead of retrying the write or announcing failure.
    if (item.kind !== 'agent' && item.toBuild && (other || app.client)) {
      if (lostReply(e)) {
        void verifyUpdate(app, item.machineId, item.toBuild);
        return;
      }
      if ((e as { code?: string } | null)?.code === 'not-found') {
        if (other) void load(app, other);
        else readNow(app);
        app.warn('This update is no longer available. Check for updates again.');
        return;
      }
    }
    if (item.kind === 'agent' && lostReply(e)) void reconcileJobs(app, other);
    app.warn(updateError(e));
  }
}

// A start reply only acknowledges the job. Use events for progress and reconcile a missed end
// with the target engine. Never restart a computer whose provider jobs are still running.
async function waitForProvider(app: App, item: UpdItem, id: string) {
  const other = onId(app, item.machineId);
  for (let poll = 1; ; poll++) {
    const job = jobOn(app, item.machineId, item.agentId!);
    if (job?.id === id && job.state !== 'working') return;
    await new Promise((resolve) => setTimeout(resolve, 250));
    if (poll % 12) continue;
    const { jobs } = await callOn(app, item.machineId, 'agent.jobs', {});
    const current = jobs.find((j) => j.id === id);
    if (!current) throw new Error(`Could not confirm the update of ${item.name}.`);
    onAgentJob(other ? { ...current, machineId: other } : current);
    if (current.state !== 'working') return;
  }
}

export async function applyAll(app: App, groups: UpdGroup[]) {
  const store = there(app);
  if (store.applying) return;
  store.applying = true;
  try {
    const order = updateAllOrder(groups);
    const blocked = new Set<string>();
    // One installer per computer avoids competing package managers and exhausting job slots.
    await Promise.all(groups.map(async ({ machine, items }) => {
      try {
        for (const i of items) {
          if (i.kind !== 'agent' || !i.agentId) continue;
          const running = jobOn(app, machine.id, i.agentId);
          const id = running?.state === 'working' ? running.id : i.working ? i.jobId : (await applyUpdate(app, i))?.id;
          if (id) await waitForProvider(app, i, id);
          else blocked.add(machine.id);
        }
      } catch (e) {
        blocked.add(machine.id);
        app.warn(updateError(e));
      }
    }));
    for (const i of order) if (i.kind !== 'agent' && !blocked.has(i.machineId)) await applyUpdate(app, i);
  } finally {
    store.applying = false;
  }
}
