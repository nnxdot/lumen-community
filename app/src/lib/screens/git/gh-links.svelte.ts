// Round 16, lane ghlinks: where a GitHub link opens. In Lumen (the setting's default, Settings → General): beside the
// thread on a computer, as a page of its own on a phone and a Fold, or in a window of its own; in the browser with
// the setting, a modifier key (⌘ or Ctrl) or the link's menu. In the first script, small: the setting, what is open,
// and the choice of where; the page itself loads when first opened (GhView.svelte).
import type { App } from '../../state/app.svelte';
import { readGh, type GhAt } from './gh-url';

const KEY = 'lumen-next.ghlinks';
function read(): boolean {
  try {
    const v = localStorage.getItem(KEY);
    // Before round 16 GitHub links followed Open links in Lumen: one turned off there opens them in the browser still.
    return v ? v !== 'browser' : localStorage.getItem('lumen-next.links') !== 'browser';
  } catch {
    return true;
  }
}
export const ghLinks = $state({ inLumen: read() });
export function setGhLinks(inLumen: boolean) {
  ghLinks.inLumen = inLumen;
  try {
    localStorage.setItem(KEY, inLumen ? 'lumen' : 'browser');
  } catch {
    /* kept for this session only */
  }
}

/** What is open, each with the links followed inside it (Back goes to the one before): beside a thread on a computer
 *  (by the thread's id), the page on a phone or a Fold, and the one a window of its own shows. Not kept: a session's. */
export const gho = $state({ pane: {} as Record<string, GhAt[]>, page: null as GhAt[] | null, win: null as GhAt[] | null });

/** A computer's pane shows beside the thread: the thread list makes room for it (list-side.svelte.ts). */
export const ghAside = $state({ on: false });

export const ghPaneOf = (id: string) => gho.pane[id]?.at(-1) ?? null;
export const ghPaneShown = (id: string) => !!gho.pane[id]?.length;

/** Closes a thread's GitHub pane. */
export function closeGhPane(id: string) {
  delete gho.pane[id];
}

/** Back on a phone and a Fold: the link before, then out of the page. */
export function closeGhPage(): boolean {
  if (!gho.page) return false;
  gho.page = gho.page.length > 1 ? gho.page.slice(0, -1) : null;
  return true;
}
export const ghDepth = () => gho.page?.length ?? 0;

/** A GitHub link the app can open itself, when the person wants that here. */
export function ghInLumen(app: App, href: string): GhAt | null {
  return ghLinks.inLumen && app.has('github') ? readGh(href) : null;
}

/** Opens a link inside Lumen. `from`: the link pressed, so a link inside an open GitHub page goes on there, and one in
 *  a thread's message opens beside that thread. */
export function openGh(app: App, at: GhAt, from?: Element | null) {
  const where = from?.closest?.('[data-ghpane]')?.getAttribute('data-ghpane');
  if (where || app.layout !== 'computer' || (app.sel && (from?.closest?.('[data-cx^="m:"]') || app.view === 'thread'))) {
    void import('./gh-cache').then((m) => m.warmPage(app, at));
  }
  if (where === 'win') return void (gho.win = [...(gho.win ?? []), at]);
  if (app.layout !== 'computer') return void (gho.page = where === 'page' && gho.page ? [...gho.page, at] : [at]);
  if (where && gho.pane[where]) return void (gho.pane[where] = [...gho.pane[where], at]);
  // Round 28 (item 108): a link in a column of Side by Side opens beside that column's thread, in the column.
  const col = from?.closest?.('[data-col]')?.getAttribute('data-col');
  if (col) return void (gho.pane[col] = [at]);
  const id = app.sel;
  if (id && (from?.closest?.('[data-cx^="m:"]') || app.view === 'thread')) {
    if (app.view !== 'thread' || app.sel !== id) app.openThread(id);
    gho.pane[id] = [at];
    return;
  }
  // Away from a thread: one of this computer's projects' in its Repository, else a window of its own, else the browser.
  void import('./gh-open').then((m) => m.openAway(app, at));
}
