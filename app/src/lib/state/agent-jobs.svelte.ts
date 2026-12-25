// AGENTSETUP.md, the little of it every screen needs: each agent's latest install, update or sign-in (from
// `agent.job`), which flow to show (opened by an agent's row in Settings, Agents, or a failure's Install and Sign in
// keys), and a notice, once on each device, when a reply finds an agent's sign-in has stopped working (AGENTS-06).
// The flows themselves load with Settings.
import { SvelteMap } from 'svelte/reactivity';
import type * as P from '../protocol/types';
import type { App } from './app.svelte';
import { inTauri } from '../engine/in-tauri';

export type FixKind = 'install' | 'update' | 'signIn' | 'path';

/** R22: the key of an agent's job: its id on the computer the app talks to, `<machineId>/<agentId>` on another
 *  computer of the set (the job's `machineId`, set by the engine that passed it on). */
export const jobKey = (machineId: string | undefined, agentId: string) => (machineId ? `${machineId}/${agentId}` : agentId);

/** Each agent's latest job, by agent (and computer, `jobKey`). */
export const agentJobs = new SvelteMap<string, P.AgentJob>();
/** R22: called with each job that ended on another computer, so its list is read again. */
export const jobEnded: { on: ((job: P.AgentJob) => void) | null } = { on: null };
export function onAgentJob(job: P.AgentJob) {
  const key = jobKey(job.machineId, job.agentId);
  const had = agentJobs.get(key);
  // A forwarded start reply or an earlier jobs snapshot can arrive after the final event.
  if (had && (had.id === job.id ? had.state !== 'working' && job.state === 'working' : had.startedAt > job.startedAt)) return;
  agentJobs.set(key, job);
  if (job.state !== 'working' && (had?.id !== job.id || had.state === 'working')) jobEnded.on?.(job);
}

/** The flow showing in Settings, Agents; R22: on another computer of the set with its `machineId`. */
export const agentFix = $state<{ open: { agentId: string; kind: FixKind; machineId?: string } | null }>({ open: null });

/** Opens Settings, Agents, on an agent's install, update or sign-in: what a failure's Install and Sign in keys do. */
export function openAgentFix(app: App, agentId: string, kind: FixKind, machineId?: string) {
  app.openSettings('agents');
  agentFix.open = { agentId, kind, ...(machineId ? { machineId } : {}) };
}

const asked = () => typeof location !== 'undefined' && new URLSearchParams(location.search).get('setup') === 'signedout';

/** AGENTS-06: once on this device for each time an agent's sign-in stopped working, a notice with Sign in. Only in the
 *  real app (or a page that asks), so other checks never meet a notice they did not make. */
export function sayStopped(app: App, agents: P.Agent[]) {
  if (!(inTauri() || asked()) || app.demo && !asked()) return;
  for (const a of agents) {
    if (!a.signedOutAt || a.problem !== 'not-signed-in') continue;
    const key = `lumen.signedOut.${app.machines.find((m) => m.self)?.id ?? 'here'}.${a.id}`;
    try {
      if (localStorage.getItem(key) === String(a.signedOutAt)) continue;
      localStorage.setItem(key, String(a.signedOutAt));
    } catch {
      /* no storage: said again next time */
    }
    const where = app.machines.find((m) => m.self)?.name ?? app.machineName;
    app.say(`${a.name}'s sign-in ended${where ? ` on ${where}` : ''}.`, () => openAgentFix(app, a.id, 'signIn'), true);
    if (app.toast) app.toast.act = 'Sign in';
    return;
  }
}
