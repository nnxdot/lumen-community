// r27-computer (item 76, docs/COMPUTER.md): using this computer, as every screen shows it: read once (`computer.get`),
// then kept by the engine's `computer` events. Settings' card, the live cards in threads and the Stop pill all read it.
import type { App } from '../state/app.svelte';
import type { Access, ComputerLive, ComputerSetParams, ComputerState } from '../protocol/types';

export const FEATURE = 'computer-use';

export const cu = $state<{ state: ComputerState | null; read: boolean }>({ state: null, read: false });

let off: (() => void) | null = null;
let followed: App | null = null;

/** Reads it and follows its changes; one follow for the whole app, however many screens ask. */
export function follow(app: App): void {
  if (followed === app) return;
  off?.();
  followed = app;
  if (!app.has(FEATURE)) {
    cu.read = true;
    return;
  }
  void app.engine
    .call('computer.get', {})
    .then((s) => (cu.state = s))
    .catch(() => {})
    .finally(() => (cu.read = true));
  off = app.engine.listen((f) => {
    if (f.event === 'computer') cu.state = (f.data as { computer: ComputerState }).computer;
  });
}

export async function set(app: App, p: ComputerSetParams): Promise<boolean> {
  try {
    cu.state = await app.engine.call('computer.set', p);
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}

/** Stop: one thread's use, or everything at once. */
export async function stop(app: App, threadId?: string): Promise<void> {
  try {
    await app.engine.call('computer.stop', threadId ? { threadId } : {});
  } catch (e) {
    app.fail(e);
  }
}

/** Who uses an app in this thread now, if anyone. */
export const liveIn = (threadId: string): ComputerLive | undefined => cu.state?.live?.find((l) => l.threadId === threadId);

/** r29-computer (item 128): the thread's last use that has ended, where its card stood under this reply. */
export const doneIn = (threadId: string, entryId: string): ComputerLive | undefined =>
  cu.state?.done?.find((l) => l.threadId === threadId && l.entryId === entryId);

/** What she set for a thread or a bot. */
export const overrideFor = (k: { threadId?: string; botId?: string }) =>
  cu.state?.overrides?.find((o) => (k.threadId && o.threadId === k.threadId) || (k.botId && o.botId === k.botId));

export const LEVELS: Access[] = ['plan', 'acceptEdits', 'auto', 'fullAccess'];
