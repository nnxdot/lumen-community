// Devices, on a computer (REMOTE.md): pairing, the switch, renaming and removing a device. Loaded with the Devices
// screen and the command menu, not in a computer's first script.
import type { App } from '../state/app.svelte';
import type * as P from '../protocol/types';
import { WP } from '../words-phone';

async function call(app: App, p: Promise<P.RemoteState>) {
  try {
    app.remote = await p;
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}
export const pairStart = (app: App) => call(app, app.engine.remotePairStart());
export const pairCancel = (app: App) => call(app, app.engine.remotePairCancel());
export async function setReach(app: App, enabled: boolean) {
  if (await call(app, app.engine.remoteSet({ enabled }))) app.say(enabled ? WP.reachOn : WP.reachOff);
}
/** Sets the relay's address, or none with "". */
export async function setRelay(app: App, address: string) {
  const a = address.trim();
  if (await call(app, app.engine.remoteSet({ relay: a }))) app.say(a ? WP.relaySet(app.remote?.relay?.address ?? a) : WP.relayCleared);
}
export async function renameDevice(app: App, id: string, name: string) {
  try {
    await app.engine.deviceUpdate({ id, name });
  } catch (e) {
    app.fail(e);
  }
}
export async function removeDevice(app: App, id: string) {
  const d = app.remote?.devices.find((x) => x.id === id);
  try {
    await app.engine.deviceRemove({ id });
    app.say(WP.deviceRemoved(d?.name ?? ''));
  } catch (e) {
    app.fail(e);
  }
}
