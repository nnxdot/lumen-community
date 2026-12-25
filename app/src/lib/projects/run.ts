// PROJECTS.md: the Run key. The script runs in a terminal of the thread on the computer (project.run); the thread's
// terminal pane (a computer) or its page (a phone, a Fold) opens on it.
import type { App } from '../state/app.svelte';
import { openTerminal } from '../terminal/pane.svelte';
import { ranHere } from './asked';

export async function runScript(app: App, threadId: string, name: string) {
  ranHere.thread = threadId;
  ranHere.id = '';
  try {
    const touch = app.layout !== 'computer';
    const r = await app.engine.call('project.run', { threadId, name, cols: touch ? 60 : 110, rows: touch ? 30 : 24 });
    ranHere.id = r.terminal.id;
    openTerminal(app, threadId);
  } catch (e) {
    ranHere.thread = '';
    app.fail(e);
  }
}

/** What the Run key offers: the scripts that are not the setup first, then the setup to run again. */
export function runnable(scripts: { name: string; command: string; setup?: boolean }[] | undefined) {
  const all = scripts ?? [];
  return [...all.filter((s) => !s.setup), ...all.filter((s) => s.setup)];
}
