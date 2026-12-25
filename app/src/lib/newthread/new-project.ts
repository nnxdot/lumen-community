// Round 22 (Sam: "let me create a new project from the new thread composer on all my devices"): New thread's project
// menu ends with New project…, on a computer, a phone and a Fold. It opens the one Add a project sheet
// (projects/NewProject.svelte) on New thread's chosen computer; New thread stays where it is underneath. The project
// made there (a clone once it has finished) is chosen for the thread being written: her words, files, agent and access
// kept, and the agent fitted to that computer's (machine-agents' rule). Cancelled or failed: nothing here changes.
import type { App } from '../state/app.svelte';
import { newThreadMachine } from '../state/machine-agents.svelte';
import { openProjects } from '../projects/open.svelte';

/** Whether New thread's menu offers New project…: where this engine can make one, as Add a project is gated. */
export const canMakeProject = (app: App) => app.has('project-new');

/** Opens Add a project for the thread being written, on its chosen computer first. */
export function newProjectFromNew(app: App) {
  openProjects({ kind: 'new', machineId: newThreadMachine(app), forNew: true });
}

/** The project made from New thread's menu: chosen for the thread being written, with everything else kept. New
 *  thread shows again if something closed it meanwhile. Does nothing when there is no thread being written. */
export function madeForNew(app: App, projectId: string | undefined) {
  if (!projectId || !app.newThread) return;
  app.pickProject(projectId);
  app.showNew();
}
