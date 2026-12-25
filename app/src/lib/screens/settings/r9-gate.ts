// The one piece of round 9's Settings in the first script (a few lines): it decides whether start-r9 loads at all.
// Hide personal info on: at once, before the content, so nothing personal is drawn unmasked. The real app (its shell's
// window): once the page is idle, for plan limit alerts and What's New. A browser page (every checker's) loads none of
// it, unless it asks by name (?limits=1, ?whatsnew=1).
import type { App } from '../../state/app.svelte';
import { inTauri } from '../../engine/in-tauri';

export function startR9Soon(app: App) {
  let hide = false;
  try {
    hide = localStorage.getItem('lumen.hide') === '1';
  } catch {
    /* no storage */
  }
  const asked = /[?&](limits|whatsnew)=1/.test(location.search);
  if (!hide && !asked && !inTauri()) return;
  const go = () => void import('./start-r9.svelte').then((m) => m.startR9(app));
  const idle = (globalThis as { requestIdleCallback?: (f: () => void, o: { timeout: number }) => void }).requestIdleCallback;
  if (hide || !idle) go();
  else idle(go, { timeout: 3000 });
}
