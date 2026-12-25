// PROJECTS.md, the little every screen needs: which of a project's sheets shows (Add a project, its scripts, its
// Always Allowed list, a phone's Run), opened from the sidebar, Settings, a thread or a phone's
// menu. The sheets themselves load the first time one opens (ProjectsSheets.svelte, with projects.css).
import { ProjectsSheets } from '../state/lazy.svelte';

export type PjOpen =
  // forNew (round 22): opened from New thread's project menu; the project made is chosen for the thread being written.
  | { kind: 'new'; machineId?: string; forNew?: boolean }
  | { kind: 'scripts'; id: string }
  | { kind: 'allowed'; id: string }
  | { kind: 'run'; threadId: string }
  // Round 26: a thread with no project made a project (item 26), and a project moved to another computer (item 25).
  | { kind: 'fromThread'; threadId: string }
  | { kind: 'move'; id: string };

export const pj = $state<{ open: PjOpen | null }>({ open: null });

export function openProjects(o: PjOpen) {
  pj.open = o;
  void ProjectsSheets.get();
}
