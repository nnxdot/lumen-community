// The set (SET.md), on the Devices screen: joining another computer's set, removing a member everywhere, a guest's
// code, and answering a join that waits. Loaded with the Devices screen, not in a computer's first script.
import type { App } from '../state/app.svelte';
import { WSETD } from './words-set-devices';

export async function joinSet(app: App, link: string): Promise<boolean> {
  try {
    app.set = await app.engine.call('set.join', { link: link.trim() });
    app.say(WSETD.joined);
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}

/** Removes a member of the set (a device or a computer, this one included) from every computer. */
export async function removeMember(app: App, id: string, name: string) {
  try {
    await app.engine.deviceRemove({ id });
    app.say(WSETD.removed(name));
  } catch (e) {
    app.fail(e);
  }
}

export async function guestCode(app: App, scope: { all: true } | { threadId: string }) {
  // Older engines ignore unknown fields. Never let a single-thread request become an unrestricted invitation.
  if (!app.has('guest-scope') || ('threadId' in scope && !scope.threadId.trim())) return;
  try {
    app.remote = await app.engine.call('remote.pair.guest', 'threadId' in scope ? { threadId: scope.threadId } : {});
  } catch (e) {
    app.fail(e);
  }
}

export async function answerAsk(app: App, id: string, allow: boolean) {
  try {
    await app.engine.call('set.answer', { id, allow });
  } catch (e) {
    app.fail(e);
  }
}
