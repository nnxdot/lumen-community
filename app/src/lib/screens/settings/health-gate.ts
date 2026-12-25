// The one piece of Health in the first script (a few lines): whether health-start loads at all. The real app (its
// shell's window) loads it once the page is idle, to keep this app's crash records and to say once that Lumen hit an
// error or fixed something by itself. A browser page (every checker's) loads none of it, unless it asks (?crash=1).
import type { App } from '../../state/app.svelte';
import { inTauri } from '../../engine/in-tauri';

export function startHealthSoon(app: App) {
  if (!inTauri() && !/[?&]crash=1/.test(location.search)) return;
  const go = () => void import('./health-start.svelte').then((m) => m.startHealth(app));
  const idle = (globalThis as { requestIdleCallback?: (f: () => void, o: { timeout: number }) => void }).requestIdleCallback;
  if (idle) idle(go, { timeout: 4000 });
  else setTimeout(go, 1500);
}
