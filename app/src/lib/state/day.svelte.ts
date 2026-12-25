// Inbox zero's day (POLISH.md 20; round 9, drawings p3 and p5): one source for the list's "Done today" rows and the
// figures beside them. The engine counts the day by its computer's own clock, on read (`inbox.day`, PROTOCOL-2.md);
// it is asked while inbox zero shows: when it first shows, when a thread is done or undone, when an agent starts or
// stops, and when the window comes back, never on a timer. The rows are the engine's `doneIds` that the list still
// holds as done, and the figure is how many rows there are, so the two can never disagree (the owner's fault: 7 done
// in the list, 8 beside it). An engine before round 9 has no ids: then every done thread is listed and no figure is
// shown for it.
import { onMount } from 'svelte';
import type { App } from './app.svelte';
import type { DayTally } from '../protocol/types';

/** `arrive`: inbox zero came after the last item by a click or by itself (POLISH.md 57), so the day rises in. */
export const today = $state<{ t: DayTally | null; arrive: boolean }>({ t: null, arrive: false });
let asked = 0;

async function ask(app: App) {
  if (!app.has('inbox-day')) return;
  const n = ++asked;
  try {
    const r = await app.engine.call('inbox.day', {});
    if (n === asked) today.t = r;
  } catch {
    // Without the figures the page still says inbox zero; nothing to tell the person.
  }
}

/** The "Done today" rows: the engine's ids still done in the list, newest done first. */
export function doneToday(app: App): string[] {
  const ids = today.t?.doneIds;
  if (!ids) return app.done;
  void app.done;
  return ids.filter((id) => {
    const s = app.shells.get(id);
    return !!s && s.done && !s.archived;
  });
}

/** The figure for "done today", or null when the engine cannot say (no ids). */
export function doneFigure(app: App): number | null {
  return today.t?.doneIds ? doneToday(app).length : null;
}

/** Keeps the day fresh while `on()` holds; called in a component's script. */
export function watchDay(app: App, on: () => boolean) {
  $effect(() => {
    if (!on() || app.status !== 'open') return;
    void app.done.length;
    void app.working;
    void ask(app);
  });
  onMount(() => {
    const back = () => !document.hidden && on() && void ask(app);
    document.addEventListener('visibilitychange', back);
    return () => document.removeEventListener('visibilitychange', back);
  });
}
