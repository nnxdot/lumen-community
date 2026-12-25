// At start (Host.svelte): with a scene chosen on this device, the background's code is fetched and draws; with None
// (the default) nothing more loads, so the first script carries only this and prefs.ts. Another window of the app
// that changes the choice is followed through the storage event (a listener; nothing runs at rest).
import { DOTS_KEY, readDots } from './prefs';

let mod: Promise<typeof import('./paint')> | null = null;

function follow() {
  const p = readDots();
  if (p.scene === 'none' && !mod) return;
  (mod ??= import('./paint')).then((m) => m.showDots(p), () => (mod = null));
}

let started = false;
export function startDots() {
  if (started || typeof window === 'undefined') return;
  started = true;
  follow();
  addEventListener('storage', (e) => {
    if (e.key === DOTS_KEY || e.key === null) follow();
  });
}
