// Keep existing place shortcuts stable. The old second slot stays unassigned.
import type { App } from '../state/app.svelte';
import { goTo, placeOfKey, placesOf } from './places';

export function installPlaceKeys(app: App) {
  const onKey = (e: KeyboardEvent) => {
    const mod = app.os === 'mac' ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
    if (!mod || e.altKey || e.shiftKey || app.layout !== 'computer' || e.defaultPrevented) return;
    const id = placeOfKey(e.key);
    if (!id) return;
    const t = e.target as Element | null;
    if (t?.closest?.('[role=menu], [role=dialog], [role=alertdialog], .xterm')) return;
    e.preventDefault();
    if (placesOf(app).some((p) => p.id === id)) goTo(app, id);
  };
  window.addEventListener('keydown', onKey);
  return () => {
    window.removeEventListener('keydown', onKey);
  };
}
