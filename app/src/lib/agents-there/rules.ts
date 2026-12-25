// R22 (Agents per computer, and the update key): the rules, apart from any screen so they are tested alone. What
// counts as an update, which ones Lumen can make (her rule: an agent Lumen can't update is shown in Agents only, never
// under the update key), how the updates of every computer of the set are grouped (this computer first) and counted.
import type * as P from '../protocol/types';

/** The fields the `updates` lane adds to `Agent` (read as optional: an engine before it leaves them out). */
export interface AgentUpdates {
  latest?: string;
  canUpdate?: boolean;
  updateWay?: string;
  autoUpdate?: boolean;
}
export type AgentX = P.Agent & AgentUpdates;
export const ux = (a: P.Agent): AgentX => a as AgentX;

/** Compares two versions by their numbers ("2.1.10" > "2.1.9"); words after a number are ignored. */
export function cmpVersion(a: string, b: string): number {
  const nums = (v: string) => (v.match(/\d+/g) ?? []).map(Number);
  const x = nums(a);
  const y = nums(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** The newer version an installed agent could have, or undefined. Another account of one program (`base`) never has
 *  one of its own: the program's update covers it. */
export function newer(a: P.Agent): string | undefined {
  const x = ux(a);
  if (!a.installed || !a.version || !x.latest || a.base) return undefined;
  return cmpVersion(x.latest, a.version) > 0 ? x.latest : undefined;
}
/** Lumen can update it, and there is something to update to. */
export const updatable = (a: P.Agent) => !!newer(a) && ux(a).canUpdate === true;
/** Newer exists but Lumen can't install it: "Update on its website", in Agents only. */
export const onWebsite = (a: P.Agent) => !!newer(a) && ux(a).canUpdate !== true;

export type UpdKind = 'agent' | 'app' | 'engine';
export interface UpdItem {
  /** Unique across the set: `<machineId>:<agentId | lumen>`. */
  key: string;
  machineId: string;
  kind: UpdKind;
  agentId?: string;
  name: string;
  from?: string;
  to?: string;
  /** Round 25 (lane fix): Lumen's own builds, so a row whose versions are alike names them (every Next build is 0.1.0). */
  fromBuild?: number;
  toBuild?: number;
  /** An agent with other accounts: how many one update covers. */
  accounts?: number;
  /** It failed: the words why. */
  failed?: string;
  jobId?: string;
  working?: boolean;
}
export interface UpdGroup {
  machine: P.Machine;
  items: UpdItem[];
}
/** What the update key knows of one computer. `cached`: it can't be reached, nothing there can be updated now. */
export interface MachineAgents {
  agents: P.Agent[];
  update?: P.UpdateState | null;
  cached?: boolean;
}

export function confirmed(item: UpdItem, data?: MachineAgents): boolean {
  if (!data || data.cached) return false;
  if (item.kind !== 'agent') return !!item.toBuild && (data.update?.build ?? 0) >= item.toBuild;
  const a = data.agents.find((a) => a.id === item.agentId);
  return !!(a?.installed && a.version && item.to && cmpVersion(a.version, item.to) >= 0);
}

export function lumenName(kind: 'app' | 'engine', os: P.Machine['os']) {
  if (kind === 'engine') return 'Lumen Server';
  return os === 'mac' ? 'Lumen for Mac' : os === 'windows' ? 'Lumen for Windows' : 'Lumen';
}

/** Lumen itself on a computer: its offer (an app restarts, a lone engine installs between turns), or its failure. */
export function lumenItem(m: P.Machine, u: P.UpdateState | null | undefined): UpdItem | null {
  if (!u || !u.setUp) return null;
  const kind: 'app' | 'engine' = u.carrier === 'app' ? 'app' : 'engine';
  const base = { key: `${m.id}:lumen`, machineId: m.id, kind, name: lumenName(kind, m.os) };
  const builds = { fromBuild: u.build, ...(u.offer ? { toBuild: u.offer.build } : {}) };
  if (u.phase === 'failed' && u.error) return { ...base, from: u.version, ...(u.offer ? { to: u.offer.version } : {}), ...builds, failed: u.error };
  if (!u.offer || u.offer.build <= u.build) return null;
  return { ...base, from: u.version, to: u.offer.version, ...builds, ...(u.phase === 'downloading' || u.phase === 'installing' || u.phase === 'checking' || !!u.restartAsked || (kind === 'engine' && u.phase === 'ready') ? { working: true } : {}) };
}

/** The updates of every computer that can be reached now, grouped by computer, this computer first. `job` gives an
 *  agent's latest job there (a failed update shows Try again until a later one ends well). */
export function updatesOf(
  machines: P.Machine[],
  by: Record<string, MachineAgents | undefined>,
  job: (machineId: string, agentId: string) => P.AgentJob | undefined,
): UpdGroup[] {
  const order = [...machines.filter((m) => m.self), ...machines.filter((m) => !m.self)];
  const out: UpdGroup[] = [];
  for (const m of order) {
    const d = by[m.id];
    if (!d || d.cached || !m.online) continue;
    const items: UpdItem[] = [];
    const l = lumenItem(m, d.update);
    if (l) items.push(l);
    for (const a of d.agents) {
      if (a.base || a.bot) continue;
      const j = job(m.id, a.id);
      const base = { key: `${m.id}:${a.id}`, machineId: m.id, kind: 'agent' as const, agentId: a.id, name: a.name };
      const accounts = 1 + d.agents.filter((x) => x.base === a.id).length;
      const many = accounts > 1 ? { accounts } : {};
      if (j?.kind === 'update' && j.state === 'failed' && ux(a).canUpdate === true && (!ux(a).latest || !a.version || !!newer(a))) {
        items.push({ ...base, ...many, from: a.version, ...(newer(a) ? { to: newer(a) } : {}), failed: j.words ?? 'The update failed.', jobId: j.id });
        continue;
      }
      if (!updatable(a) && !(j?.state === 'working' && j.kind === 'update')) continue;
      items.push({ ...base, ...many, from: a.version, to: newer(a), ...(j?.state === 'working' && j.kind === 'update' ? { working: true, jobId: j.id } : {}) });
    }
    if (items.length) out.push({ machine: m, items });
  }
  return out;
}

export function counts(groups: UpdGroup[]) {
  let total = 0;
  let failed = 0;
  for (const g of groups) {
    total += g.items.length;
    failed += g.items.filter((i) => i.failed).length;
  }
  return { total, failed, machines: groups.length };
}

/** What Update all does, in order: Lumen's own restart on this computer goes last, after everything else is asked. */
export function updateAllOrder(groups: UpdGroup[]): UpdItem[] {
  const all = groups.flatMap((g) => g.items).filter((i) => !i.working);
  const self = groups.find((g) => g.machine.self)?.machine.id;
  const programs = all.filter((i) => i.kind === 'agent');
  const lumen = all.filter((i) => i.kind !== 'agent');
  return [...programs, ...lumen.filter((i) => i.machineId !== self), ...lumen.filter((i) => i.machineId === self)];
}

/** A computer's list, said in its header ("10 agents · 2 updates · 1 to sign in"). Bots and ACP agents count. */
export function summaryOf(agents: P.Agent[]) {
  const here = agents.filter((a) => a.installed && a.id !== 'fake');
  return {
    agents: here.length,
    updates: here.filter(updatable).length,
    signIn: here.filter((a) => a.problem === 'not-signed-in').length,
    missing: agents.filter((a) => !a.installed && a.problem !== 'not-here' && !a.base && a.id !== 'fake' && !a.bot),
  };
}
