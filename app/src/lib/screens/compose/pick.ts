// Round 27 (lane picker, items 73 and 81, Sam's two asks). The model picker's choice while it is open.
// - A thread's picker holds what is pressed in it (agent, model, effort) and tells the thread once, when the picker
//   closes: moving between agents changes nothing in the thread, so the switch line comes once (73).
// - Pressing an agent picks its default model and effort at once (Settings' default for that agent, else the agent's
//   own model and its own effort), so there is never a "pick a model" state; leaving the picker keeps that.
// - The search at the picker's top looks through every agent's models (71), in Favourites through the favourites.
import type { Agent, Model } from '../../protocol/types';
import { matches, modelName, providerOf } from '../../models-r12';
import { manyProviders } from '../../newthread/model-groups';
import { effortLevels, keptEffort } from './effort-key';

/** What the picker has chosen: an agent, its model (undefined: the agent's own default) and its effort (undefined:
 *  Auto, the model's own). */
export type Held = { fast?: boolean; agentId: string; model?: string; effort?: string };

type Starts = { startsWith(agentId: string): { model?: string; effort?: string }; agent(id?: string): Agent | undefined };

/** An agent just pressed: its default model and effort. The thread's own agent comes back as the thread has it. */
export function pressAgent(app: Starts, agentId: string, thread?: Held, source?: Agent): Held {
  if (thread && thread.agentId === agentId) return { ...thread };
  const a = source ?? app.agent(agentId);
  const s = app.startsWith(agentId);
  const model = source?.models.length && s.model && !source.models.some(m => m.id === s.model)
    ? source.defaultModel : s.model ?? a?.defaultModel;
  const levels = effortLevels(a, model);
  const effort = s.effort && levels.includes(s.effort) ? s.effort : undefined;
  return { agentId, ...(model ? { model } : {}), ...(effort ? { effort } : {}) };
}

/** Another model of the same agent: its effort kept where that model has the level, else the nearest (effort-key.ts). */
export function pressModel(agent: Agent | undefined, held: Held, model: string): Held {
  const k = keptEffort(held.effort, effortLevels(agent, held.model), effortLevels(agent, model));
  const effort = k === undefined ? held.effort : k || undefined;
  return { agentId: held.agentId, ...(model === (held.model ?? agent?.defaultModel) && held.fast !== undefined ? { fast: held.fast } : {}), model, ...(effort ? { effort } : {}) };
}

/** Whether two choices say the same: an unnamed model is the agent's default. */
export function samePick(a: Held, b: Held, agent?: Agent): boolean {
  const m = (x: Held) => x.model ?? agent?.defaultModel;
  return a.agentId === b.agentId && m(a) === m(b) && (a.effort ?? '') === (b.effort ?? '');
}

type Sets = {
  setAgent(id: string, agentId: string): Promise<unknown>;
  setModel(id: string, model: string, effort?: string): Promise<unknown>;
  setEffort(id: string, effort: string): Promise<unknown>;
};

/** Tell the thread what the picker ended on, once: another agent with its model and effort right after (the
 *  thread's line folds them into one switch, thread/switches.ts), or the same agent's model or effort. */
export async function commitPick(app: Sets, id: string, from: Held, to: Held): Promise<void> {
  if (to.agentId !== from.agentId) {
    // A busy session or an active goal can refuse this change. Never send the
    // destination model or effort to the provider that remained selected.
    if (await app.setAgent(id, to.agentId) === false) return;
    if (to.model) await app.setModel(id, to.model, to.effort);
    else if (to.effort) await app.setEffort(id, to.effort);
    return;
  }
  if (to.model && to.model !== from.model) return void (await app.setModel(id, to.model, (to.effort ?? '') !== (from.effort ?? '') ? (to.effort ?? '') : undefined));
  if ((to.effort ?? '') !== (from.effort ?? '')) await app.setEffort(id, to.effort ?? '');
}

/** A model and its agent, as the search finds them. */
export type Hit = { a: Agent; m: Model };

/** Whether every word typed is in the model's names, its maker, where it comes from, or its agent's name. */
export function hitOf(a: Agent, m: Model, q: string): boolean {
  const terms = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!terms.length) return false;
  const name = a.name.toLowerCase();
  return terms.every((t) => name.includes(t) || matches(m, t));
}

/** Every model of these agents the words find, in the agents' order. */
export function searchAll(agents: readonly Agent[], q: string): Hit[] {
  return agents.flatMap((a) => a.models.filter((m) => hitOf(a, m, q)).map((m) => ({ a, m })));
}

/** The favourites the words find: starred models, and starred agents by name. */
export function searchFav(models: readonly Hit[], agents: readonly Agent[], q: string): { models: Hit[]; agents: Agent[] } {
  const t = q.trim().toLowerCase();
  return { models: models.filter((h) => hitOf(h.a, h.m, t)), agents: t ? agents.filter((a) => a.name.toLowerCase().includes(t)) : [...agents] };
}

/** Where a model comes from, said on its row where its agent's models come from several places (OpenCode's). */
export const sourceOf = (a: Agent | undefined, m: Model) => (a && manyProviders(a.models) ? providerOf(m) : '');

type Names = { agentName(id?: string): string; modelName(agentId: string, model?: string): string | undefined; agent(id?: string): Agent | undefined };

/** What the composer's key says for a held choice (the picker open on it): the agent, the model, its effort's name
 *  where the model has that level, and where the model comes from where that is said. */
export function heldWords(app: Names, h: Held, effortName: (e: string) => string, withSource: boolean) {
  const agent = app.agent(h.agentId);
  const m = agent?.models.find((x) => x.id === (h.model ?? agent?.defaultModel));
  return {
    agentId: h.agentId,
    name: app.agentName(h.agentId),
    model: app.modelName(h.agentId, h.model) ?? (m ? modelName(m) : undefined),
    effortWord: h.effort && effortLevels(agent, h.model).includes(h.effort) ? effortName(h.effort) : undefined,
    prov: m && withSource ? sourceOf(agent, m) : '',
  };
}
