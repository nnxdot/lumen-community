// Settings → Cloud (docs/CLOUD.md): the state read when the part opens, then kept by the engine's `cloud` events.
// Nothing runs while nothing changes.
import type { App } from '../state/app.svelte';
import type { CloudProvider, CloudState } from '../protocol/types';

export const cloud = $state<{ s: CloudState | null; read: boolean }>({ s: null, read: false });

/** Reads Cloud and follows its changes while the part is open; the returned function stops following. */
export function follow(app: App): () => void {
  if (!app.has('cloud')) {
    cloud.read = true;
    return () => {};
  }
  void app.engine
    .call('cloud.get', {})
    .then((s) => (cloud.s = s))
    .catch(() => {})
    .finally(() => (cloud.read = true));
  return app.engine.listen((f) => {
    if (f.event === 'cloud') cloud.s = (f.data as { cloud: CloudState }).cloud;
  });
}

// Round 27 (Sam's 62): a cloud computer elsewhere (its card in Devices) wears its provider's mark, so the state is read
// once there too, and kept by the same events from then on (one listener for the app's life, idle while nothing changes).
let kept = false;
/** Reads Cloud once and keeps it, for the places outside Settings → Cloud that name a server's provider. */
export function keep(app: App): void {
  if (kept || app.client || !app.has('cloud')) return;
  kept = true;
  follow(app);
}
/** The provider of the cloud server that is this member of the set or this machine, if it is one. */
export function providerOf(id: string | undefined): CloudProvider | undefined {
  if (!id) return undefined;
  return cloud.s?.servers.find((x) => x.member === id || x.machineId === id)?.provider;
}
