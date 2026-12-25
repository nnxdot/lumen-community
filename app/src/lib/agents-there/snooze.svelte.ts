// Round 27 (lane updates, Sam's 59): Not now, kept on this device (its own choice, as the drawing says: another
// device still shows its key) and across restarts, in the page's storage. The rules are in snooze.ts.
import type { App } from '../state/app.svelte';
import { allUpdates, selfId } from './store.svelte';
import { holds, putOffAll, readSnooze, type Snooze, type SnoozeFor } from './snooze';

const KEY = 'lumen-next.updates-not-now';

function kept(): Snooze | null {
  try {
    return readSnooze(JSON.parse(localStorage.getItem(KEY) || 'null'));
  } catch {
    return null;
  }
}
function keep(s: Snooze | null) {
  try {
    if (s) localStorage.setItem(KEY, JSON.stringify(s));
    else localStorage.removeItem(KEY);
  } catch {
    /* no storage: kept for this session only */
  }
}

export const notNow = $state<{ s: Snooze | null }>({ s: typeof localStorage === 'undefined' ? null : kept() });

/** Every update listed now, put off. */
export function putOff(app: App, f: SnoozeFor) {
  const u = allUpdates(app);
  const items = u.groups.flatMap((g) => g.items);
  const self = selfId(app);
  const build = items.find((i) => i.kind === 'app' && i.machineId === self)?.toBuild ?? items.find((i) => i.machineId === self && i.toBuild)?.toBuild;
  notNow.s = putOffAll(f, items, Date.now(), build);
  keep(notNow.s);
}

/** Resume: the key comes back now. */
export function resume() {
  notNow.s = null;
  keep(null);
}

/** The updates waiting now and whether they are put off; `minute` keeps it moving as the clock does. Nothing under
 *  way is ever hidden. */
export function waitingNow(app: App) {
  const u = allUpdates(app);
  const items = u.groups.flatMap((g) => g.items);
  const s = notNow.s;
  const on = holds(s, items, Math.max(app.minute, Date.now())) && !items.some((i) => i.working);
  return { u, items, on, s: on ? s : null };
}
