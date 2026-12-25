// Round 19, lane addons-screens (ADDONS.md §3.1 pane, §8): opening and closing add-on panes, and the keys that do it:
// one per pane on the thread's bar on a computer (with Terminal, Files, Preview; they fold into More with them), and
// rows in the thread's ⋯ and the list's ⋯ on a phone and a Fold. One pane at a time beside a thread, as GitHub's.
import type { App } from '../../state/app.svelte';
import { adp } from './page.svelte';
import { partsHere } from './live.svelte';
import { WAS } from './words';
export { adp, closeAddonPage } from './page.svelte';

const iconOf = (icon?: string) => (icon?.startsWith('icon:') ? icon.slice(5) : 'layout-grid');
/** The key on a computer's bar for a thread: its own panes and the global ones. */
export function paneKey(id: string, scope?: string) {
  return scope === 'global' ? '*' : id;
}

/** Opens a pane: beside the thread on a computer, as a page on a phone and a Fold. */
export function openAddonPane(app: App, addonId: string, partId: string, threadId: string | null) {
  const p = partsHere(app, 'pane').find((x) => x.a.id === addonId && x.p.id === partId);
  if (!p) return;
  const at = { addonId, partId, threadId };
  if (app.layout !== 'computer') return void (adp.page = at);
  // A global pane stays beside whichever thread is on screen ("*"); a thread's pane is that thread's.
  if (p.p.scope === 'global') {
    for (const k of Object.keys(adp.pane)) delete adp.pane[k];
    adp.pane['*'] = { ...at, threadId: null };
    return;
  }
  const tid = threadId ?? app.detail?.id ?? null;
  if (!tid) return;
  delete adp.pane['*'];
  adp.pane[tid] = { ...at, threadId: tid };
}
/** The pane beside a thread: its own, else the global one. */
export const paneBeside = (threadId: string) => adp.pane[threadId] ?? adp.pane['*'];
export function closeAddonPane(threadId: string) {
  if (adp.pane[threadId]) delete adp.pane[threadId];
  else delete adp.pane['*'];
}
export const addonPaneShown = (threadId: string) => !!paneBeside(threadId);

export interface PaneTool {
  id: `addon:${string}`;
  icon: string;
  on: boolean;
  label: string;
  tip: string;
  act: () => void;
}
/** The add-on panes' keys for a thread's bar (screens/bar/tools.svelte.ts adds them after its own). */
export function addonTools(app: App, id: string): PaneTool[] {
  if (app.layout !== 'computer' || app.guest) return [];
  const open = paneBeside(id);
  return partsHere(app, 'pane').map(({ a, p }) => {
    const on = !!open && open.addonId === a.id && open.partId === p.id;
    const title = p.title || a.name;
    const label = on ? WAS.hide(title) : WAS.open(title);
    return { id: `addon:${a.id}/${p.id}` as const, icon: iconOf(p.icon ?? a.icon), on, label, tip: label, act: () => (on ? closeAddonPane(id) : openAddonPane(app, a.id, p.id, id)) };
  });
}
/** The rows for a phone's and a Fold's ⋯: a thread's shows every pane, the list's only the global ones. */
export function addonRows(app: App, threadId: string | null) {
  if (app.guest) return [];
  return partsHere(app, 'pane')
    .filter(({ p }) => threadId || p.scope === 'global')
    .map(({ a, p }) => ({ key: `${a.id}/${p.id}`, icon: iconOf(p.icon ?? a.icon), title: p.title || a.name, sub: p.title && p.title !== a.name ? a.name : '', act: () => openAddonPane(app, a.id, p.id, threadId) }));
}
