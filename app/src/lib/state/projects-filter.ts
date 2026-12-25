// Round 15, lane desk (item 5, docs/reports/R15-DESK.md): the list may show several projects at once. One project
// chosen stays `{ projectId }` (as every place that reads one project expects); two or more are `{ projects }`, in
// the order they were added; none is no filter. Kept like the one project was: in the App's `filter`, for as long as
// the place stays (moving to another place clears it, as before).
import type { Filter } from './app.svelte';

/** The projects the list shows now: none (every project, or a machine or a tag chosen), one, or several. */
export function chosenProjects(f: Filter): string[] {
  if (!f) return [];
  if ('projectId' in f) return [f.projectId];
  if ('projects' in f) return f.projects;
  return [];
}

/** The filter for these projects: none, `{ projectId }` for one, `{ projects }` for several (each once). */
export function projectsFilter(ids: readonly string[]): Filter {
  const set = [...new Set(ids)];
  if (!set.length) return null;
  return set.length === 1 ? { projectId: set[0] } : { projects: set };
}

/** The filter with this project added, or taken out if it was there. A machine or a tag chosen gives way to it. */
export function toggled(f: Filter, id: string): Filter {
  const now = chosenProjects(f);
  return projectsFilter(now.includes(id) ? now.filter((x) => x !== id) : [...now, id]);
}

/** The filter once a project is gone: the rest of the set, or none. Undefined when the filter does not change. */
export function without(f: Filter, id: string): Filter | undefined {
  const now = chosenProjects(f);
  return now.includes(id) ? projectsFilter(now.filter((x) => x !== id)) : undefined;
}
