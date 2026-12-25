// Round 27 (lane lists, Sam's 66, "the new thread button doesnt open the new thread view in half the tabs"): the list's
// + key, on every place of a computer, a phone and the Fold. On a computer Schedules, Spending and the Repository draw
// their own page where a thread shows, so app.startNew set New thread up out of sight; it now opens over the Inbox
// there (state/app.svelte.ts). The place's own project comes with it: the Repository's, the chosen schedule's; a
// computer chosen in the filter is startNew's own.
import type { App } from '../state/app.svelte';

/** The project of the place on screen, where it has one beyond the list's filter. */
async function placeProject(app: App): Promise<string | undefined> {
  if (app.view === 'git') return (await import('../screens/git/repo.svelte')).repoOf(app).projectId ?? undefined;
  if (app.nav === 'schedules') {
    const sc = app.schedules;
    return sc.list?.find((s) => s.id === sc.sel)?.projectId || undefined;
  }
  return undefined;
}

/** New thread from the + key of the place on screen. */
export async function newHere(app: App) {
  const pid = await placeProject(app);
  app.startNew();
  if (pid && app.newThread && app.project(pid)) app.pickProject(pid);
}
