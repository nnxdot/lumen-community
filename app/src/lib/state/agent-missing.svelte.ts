// r16-devin: the plan of each agent that isn't installed, asked once of the computer it is on (`agent.plan`): where
// Lumen looked for it (the chip's tip) and its own page (Learn more). One list per engine, so a phone steering another
// computer never shows this one's. Asked from an effect, never while drawing; asked again once it is installed and
// gone again, or after Check again.
import { SvelteMap } from 'svelte/reactivity';
import type { Agent, AgentPlan } from '../protocol/types';
import type { App } from './app.svelte';

const byEngine = new WeakMap<object, SvelteMap<string, AgentPlan>>();
const asked = new WeakMap<object, Set<string>>();

function maps(app: App) {
  const e = app.engine as object;
  let m = byEngine.get(e);
  if (!m) byEngine.set(e, (m = new SvelteMap()));
  let a = asked.get(e);
  if (!a) asked.set(e, (a = new Set()));
  return [m, a] as const;
}

/** The plan read for an agent that isn't installed, once it has come. */
export function missingPlan(app: App, a: Agent, key = a.id): AgentPlan | undefined {
  if (a.installed) return undefined;
  return maps(app)[0].get(key);
}

/** Asks for it, once (from an effect). A failure is asked again the next time. */
/** R22: `key` and `ask` name another computer of the set (its job key, its calls); this computer's by default. */
export function wantMissingPlan(app: App, a: Agent, key = a.id, ask: (agentId: string) => Promise<AgentPlan> = (agentId) => app.engine.call('agent.plan', { agentId })) {
  if (!app.has('agent-setup')) return;
  const [m, seen] = maps(app);
  if (a.installed) {
    seen.delete(key);
    if (m.has(key)) m.delete(key);
    return;
  }
  if (seen.has(key)) return;
  seen.add(key);
  ask(a.id).then(
    (p) => m.set(key, p),
    () => seen.delete(key),
  );
}

/** Check again: every plan is asked anew. */
export function forgetMissingPlans(app: App) {
  const [m, seen] = maps(app);
  seen.clear();
  m.clear();
}
