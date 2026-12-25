// Round 23 (R23-PERF.md 5): lists the engine sends whole (agents, projects, computers) looked up by id from a map made
// once for each list, and an agent's models by id from a map made once for each list of models (OpenCode's can hold
// hundreds), where every row and message scanned the list on each read.
import type * as P from '../protocol/types';

export function byId<T extends { id: string }>(list: readonly T[]): Map<string, T> {
  const m = new Map<string, T>();
  // The first of an id wins, as `find` gave it.
  for (const x of list) if (!m.has(x.id)) m.set(x.id, x);
  return m;
}

const models = new WeakMap<readonly P.Model[], { n: number; m: Map<string, P.Model> }>();
/** The agent's model with this id. Kept by the list itself, and made again if the list's length changed in place. */
export function modelOf(agent: P.Agent | undefined, id: string): P.Model | undefined {
  const list = agent?.models;
  if (!list) return undefined;
  let c = models.get(list);
  if (!c || c.n !== list.length) models.set(list, (c = { n: list.length, m: byId(list) }));
  return c.m.get(id);
}
