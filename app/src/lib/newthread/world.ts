// What the search filters match against, from what the app holds (filters.ts).
import type { App } from '../state/app.svelte';
import { HAVES, KEYS, STATES, agentWord, hintValues, type FilterKey, type Query, type World } from './filters';
import { allTags } from '../filing/actions';
import { agentsAnywhere } from '../state/machine-agents.svelte';

export function worldOf(app: App): World {
  return {
    agentNames: (id) => {
      const a = app.agent(id);
      return [id, a?.name ?? '', app.agentName(id)].filter(Boolean);
    },
    projectName: (id) => app.project(id)?.name,
    machineName: (id) => app.machines.find((m) => m.id === id)?.name,
    projects: app.projects.map((p) => p.name),
    machines: app.machines.map((m) => m.name),
  };
}

/** The values a key offers, from what the app has: its agents, projects and computers, or the fixed words. */
export function valuesOf(app: App, key: FilterKey): string[] {
  switch (key) {
    case 'agent':
      // Round 22: the agents her computers have (this one's, and every other's it has heard), never one none has.
      return [...new Set(agentsAnywhere(app).filter((a) => !a.bot).map((a) => agentWord(a.name)))];
    case 'project':
      return app.projects.map((p) => p.name);
    case 'on':
      return app.machines.map((m) => m.name);
    case 'is':
      return [...STATES];
    case 'has':
      return [...HAVES];
    case 'tag':
      return allTags(app);
  }
}

/** The hints under the field: while a filter's value is typed, its values; otherwise none. */
export function hintsFor(app: App, q: Query): { key: FilterKey; values: string[] } | null {
  if (!q.completing) return null;
  const { key, value } = q.completing;
  // A tag already taken as a filter is not offered again.
  const taken = key === 'tag' ? q.filters.filter((f) => f.key === 'tag').map((f) => f.value) : [];
  const values = hintValues(valuesOf(app, key).filter((v) => !taken.includes(v)), value).slice(0, 8);
  return values.length ? { key, values } : null;
}
export { KEYS };
