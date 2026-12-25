// Several threads picked in the Inbox at once (SHELL-05, round 9), as the current Lumen's Inbox (`InboxActions`): on a
// computer a click with Ctrl (⌘ on a Mac) adds or takes one away, a click with Shift picks everything up to it, Ctrl+Shift+X picks
// the selected row and Shift+arrows pick as they move; Esc lets go. On a phone and a Fold a row's menu offers Select,
// and while anything is picked a tap picks or lets go. What the keys and the bar do then acts on every picked thread
// (state/bulk.ts, loaded when first used). Only this small part is in the first script.
import { SvelteSet } from 'svelte/reactivity';
import type { App } from './app.svelte';

export const picked = new SvelteSet<string>();

/** Picking is for the Inbox's lists only. */
export const canPick = (app: App) => app.nav === 'inbox';

export function clearPicks() {
  if (picked.size) picked.clear();
}

/** What a key or the bar acts on: everything picked, in the list's order, else the selection. */
export function targets(app: App): string[] {
  if (!picked.size) return app.sel ? [app.sel] : [];
  return app.listOrder().filter((id) => picked.has(id));
}

/** Picks or lets go of one. Starting to pick on a computer takes the selected row in with it. */
export function togglePick(app: App, id: string) {
  if (!picked.size && app.layout !== 'phone' && app.sel && app.sel !== id) picked.add(app.sel);
  if (picked.has(id)) picked.delete(id);
  else picked.add(id);
  if (app.layout !== 'phone' && picked.size) app.select(id);
}

/** A row's click: with Ctrl or ⌘ it picks one, with Shift everything from the selection to it; while picking on a
 *  touch screen a tap picks. True when the click was taken. */
export function pickClick(app: App, id: string, e: MouseEvent): boolean {
  if (!canPick(app)) return false;
  const mod = app.os === 'mac' ? e.metaKey : e.ctrlKey;
  if (app.layout === 'computer' && e.shiftKey && !mod) {
    const o = app.listOrder();
    const from = Math.max(0, o.indexOf(app.sel ?? id));
    const to = o.indexOf(id);
    if (to < 0) return false;
    for (const x of o.slice(Math.min(from, to), Math.max(from, to) + 1)) picked.add(x);
    app.select(id);
    return true;
  }
  if ((app.layout === 'computer' && mod) || (app.layout !== 'computer' && picked.size)) {
    togglePick(app, id);
    return true;
  }
  if (picked.size) clearPicks();
  return false;
}

/** The keys of picking on a computer: Ctrl+Shift+X, Shift+arrows, and Esc. True when the key was taken. */
export function pickKey(app: App, k: string, shift: boolean): boolean {
  if (!canPick(app)) return false;
  if (k === 'x' && !shift && app.sel) {
    togglePick(app, app.sel);
    return true;
  }
  if (shift && (k === 'ArrowDown' || k === 'ArrowUp')) {
    const was = app.sel;
    if (was) picked.add(was);
    app.move(k === 'ArrowDown' ? 1 : -1);
    if (app.sel) picked.add(app.sel);
    return true;
  }
  if (k === 'Escape' && picked.size) {
    clearPicks();
    return true;
  }
  return false;
}
