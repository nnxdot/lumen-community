// Round 26 (lane newthread, Sam's 6: "FAVORITING MODELS/PROVIDERS with a favorites 'provider' selected by default if
// it has any favorites"): her stars as one list, the rules the engine keeps them by (lumen-proto `favourites.rs`):
// trimmed, each once, in her order with the newest last, at most 100 of each. Pure, for the picker, the mock and tests.
import type { Favourites, FavouriteModel } from '../protocol/types';

export const STARS_MAX = 100;
const ID_MAX = 200;

const ok = (id: string) => !!id && [...id].length <= ID_MAX && !/\p{Cc}/u.test(id);

/** The list as the engine keeps it; null where an id can't be one or there are too many. */
export function tidyStars(f: Favourites | undefined): Favourites | null {
  const models: FavouriteModel[] = [];
  const agents: string[] = [];
  for (const m of f?.models ?? []) {
    const x = { agent: m.agent.trim(), model: m.model.trim() };
    if (!ok(x.agent) || !ok(x.model)) return null;
    if (!models.some((y) => y.agent === x.agent && y.model === x.model)) models.push(x);
  }
  for (const a of f?.agents ?? []) {
    const x = a.trim();
    if (!ok(x)) return null;
    if (!agents.includes(x)) agents.push(x);
  }
  if (models.length > STARS_MAX || agents.length > STARS_MAX) return null;
  return { ...(models.length ? { models } : {}), ...(agents.length ? { agents } : {}) };
}

export const anyStars = (f: Favourites | undefined) => !!(f?.models?.length || f?.agents?.length);
export const modelStarred = (f: Favourites | undefined, agent: string, model: string) => !!f?.models?.some((m) => m.agent === agent && m.model === model);
export const agentStarred = (f: Favourites | undefined, agent: string) => !!f?.agents?.includes(agent);

/** The list with this model's star put on or taken off (a new one last). */
export function toggleModel(f: Favourites | undefined, agent: string, model: string): Favourites {
  const models = f?.models ?? [];
  const on = modelStarred(f, agent, model);
  return { ...f, models: on ? models.filter((m) => !(m.agent === agent && m.model === model)) : [...models, { agent, model }] };
}
/** The list with this agent's star put on or taken off. */
export function toggleAgent(f: Favourites | undefined, agent: string): Favourites {
  const agents = f?.agents ?? [];
  return { ...f, agents: agents.includes(agent) ? agents.filter((a) => a !== agent) : [...agents, agent] };
}
