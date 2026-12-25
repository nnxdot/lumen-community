// Round 26 (lane composer, Sam's 33, drawing r26-notes/3-phone-offline.html): whether a thread's computer is away from
// this screen, and what the thread's head, its one line and its message box say then. Away is either of two:
// - a phone showing what it had of its computer (offline/away.svelte.ts `offline`): the computer is not answering;
// - a thread on another computer of the set that can't be reached now (devices/Far.svelte), on any device.
// Both read the same: the head says Offline, one line under it says since when, what is sent waits in the outbox.
import type { App } from '../state/app.svelte';
import type { Away } from './away.svelte';
import { memberOf } from '../words-set';
import { steady } from '../devices/steady.svelte';

export interface AwayNow {
  /** The phone's own connection (Retry reconnects it), or another computer of the set (Devices says where it is). */
  kind: 'phone' | 'far';
  /** The computer's name, for the words. */
  name: string;
  /** Since when it has not been heard from: 0 when not known. */
  since: number;
  /** The phone is trying to reach it now. */
  reaching: boolean;
}

/** The thread's computer as this screen sees it, or null while it is there. */
export function awayNow(app: App, id: string | undefined): AwayNow | null {
  if (!id) return null;
  const away = app.away as Away | null;
  const s = app.shells.get(id);
  const m = app.machine(s?.machineId);
  // Round 26, at the merge (lane head's 48): a computer tried again is not away until it is given up.
  if (m && !m.self && steady(m.id, m.online) === 'off') return { kind: 'far', name: m.name, since: memberOf(app.set, m.id)?.since ?? 0, reaching: false };
  if (!away?.offline) return null;
  return { kind: 'phone', name: away.nameOf(s?.machineId), since: away.since, reaching: app.status === 'connecting' };
}

/** Everything of this thread that waits in the outbox, in the order it goes. */
export function waitingFor(app: App, id: string | undefined) {
  const away = app.away as Away | null;
  return id && away ? away.outbox.forThread(id) : [];
}
