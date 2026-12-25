// What of the Preview pane (PREVIEW.md) is in the first script: the menu item's words, opening a preview, and the
// phone's preview page for Back. The rest (what each thread keeps, the pane, its words and stylesheet) loads the first
// time a preview is opened.
import type { App } from '../state/app.svelte';
import type { Component } from 'svelte';

export const WVP = { preview: 'Preview', openPreview: 'Open the preview' };

/** The thread whose preview page is open on a phone or a Fold. */
export const pvPage = $state({ id: null as string | null });

/** Whether a computer shows a thread's Preview pane beside it: the list makes room for it (round 12, lane r12-shell:
 *  screens/list-side.svelte.ts; until then the list stepped aside). */
export const pvAside = $state({ on: false });

/** More's Preview: a computer shows the pane beside the thread; a phone and a Fold open the page over it. */
export function openPreview(app: App, id: string) {
  if (!app.has('preview')) return;
  app.analytics?.action(app.shells.get(id))?.('preview');
  if (app.layout !== 'computer') {
    pvPage.id = id;
    return;
  }
  if (app.view !== 'thread' || app.sel !== id) app.openThread(id);
  void import('./pane.svelte').then((m) => m.showPreview(id, true));
}

/** Back on a phone: the preview page closes first. */
export function closePreviewPage() {
  if (!pvPage.id) return false;
  pvPage.id = null;
  return true;
}

let pane: Promise<Component<{ id: string }>> | null = null;
let page: Promise<Component<{ id: string }>> | null = null;
let css: Promise<void> | null = null;
function sheet() {
  return (css ??= import('./preview.css?url').then(
    (m) =>
      new Promise<void>((ok) => {
        const l = document.createElement('link');
        l.rel = 'stylesheet';
        l.href = m.default;
        l.onload = l.onerror = () => ok();
        document.head.append(l);
      }),
  ));
}
/** The computer's pane beside the thread. */
export const loadPane = () => (pane ??= Promise.all([import('./PreviewPane.svelte'), sheet()]).then(([m]) => m.default));
/** The page on a phone and a Fold. */
export const loadPage = () => (page ??= Promise.all([import('./PreviewPage.svelte'), sheet()]).then(([m]) => m.default));
