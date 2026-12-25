// What of the Files panel (PROTOCOL-2.md, "The Files panel", round 9) is in the first script: which threads show it
// on a computer (remembered on this device), the phone's and the Fold's page for Back, Go to File's key, and opening a
// file from anywhere. Everything else (the tree, the file, its words and stylesheet) loads the first time it is shown.
import type { App, Layout } from '../../state/app.svelte';
import { tick, type Component } from 'svelte';
import { keepOpen, keptOpen, type KeptOpen } from './kept';

export const WF0 = { files: 'Files', showFiles: 'Show the files', goTo: 'Go to File' };

const KEY = 'lumen-next.files';
const KEEP = 200;
function load(): { open: Record<string, 1>; w: number } {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) || 'null');
    if (v && typeof v === 'object') return { open: v.open && typeof v.open === 'object' ? v.open : {}, w: typeof v.w === 'number' ? v.w : 0 };
  } catch {
    /* none kept, or no storage */
  }
  return { open: {}, w: 0 };
}

/** `open`: threads whose pane shows on a computer; `w` its width; `page`: the thread whose Files page is open on a
 *  phone or a Fold; `file`: the file it shows alone there; `ask`: a file to open next, from Go to File or a link;
 *  `goto`: Go to File's box is open; `aside`: the thread list steps aside while a computer's pane shows. */
export const fs = $state({ ...load(), page: null as string | null, file: null as string | null, ask: null as { id: string; path: string } | null, goto: false, aside: false, at: null as { path: string; line: number } | null });

function save() {
  const ks = Object.keys(fs.open);
  for (let i = 0; i < ks.length - KEEP; i++) delete fs.open[ks[i]];
  try {
    localStorage.setItem(KEY, JSON.stringify({ open: fs.open, w: fs.w }));
  } catch {
    /* no storage: kept for this session only */
  }
}
export const filesShown = (id: string) => !!fs.open[id];
export function showFiles(id: string, on: boolean) {
  if (on) {
    delete fs.open[id];
    fs.open[id] = 1;
  } else delete fs.open[id];
  save();
}
export function setFilesWidth(px: number) {
  fs.w = Math.round(px);
  save();
}

/** More's Files: a computer shows the pane beside the thread (Preview's pane gives way); a phone and a Fold open the
 *  page over it. With `path`, that file opens in it alone (at `line`, round 16). */
export function openFiles(app: App, id: string, path?: string, line?: number) {
  if (!app.has('files-panel')) return;
  if (path) fs.ask = { id, path };
  // Round 16 (ghlinks): a path with a line, from a reply: the file opens at that line (CodeView.svelte).
  fs.at = path && line ? { path, line } : null;
  if (app.layout !== 'computer') {
    fs.page = id;
    if (!path) fs.file = null;
    return;
  }
  if (app.view !== 'thread' || app.sel !== id) app.openThread(id);
  void import('../../preview/pane.svelte').then((m) => m.previewShown(id) && m.showPreview(id, false));
  showFiles(id, true);
}

/** Ctrl P (⌘P on a Mac): Go to File, for the thread on screen. */
export function goToFile(app: App) {
  const id = app.sel;
  if (!id || !app.has('files-panel') || (app.layout === 'computer' && app.view !== 'thread')) return false;
  void loadGoto();
  fs.goto = true;
  return true;
}

/** Back on a phone: the file shown alone first, then the page. */
export function closeFilesPage() {
  if (!fs.page) return false;
  if (fs.file) fs.file = null;
  else fs.page = null;
  return true;
}
export const filesDepth = () => (fs.page ? (fs.file ? 2 : 1) : 0);

/** Round 24 (item 5): the phone's and the Fold's Files page kept in this device's storage (kept.ts) while it shows,
 *  and brought back at start, with the thread under it, when its file holds a draft or it showed a moment ago: an app
 *  the system restarted or killed opens where she was, her text in the file and "Unsaved". Host.svelte calls it once. */
export function installFilesKeep(app: App): () => void {
  let ready = false;
  let o: KeptOpen | null = app.layout === 'computer' ? null : keptOpen();
  const give = setTimeout(() => ((ready = true), (o = null)), 30_000);
  const stop = $effect.root(() => {
    $effect(() => {
      const page = fs.page;
      const file = fs.file;
      if (!ready || app.layout === 'computer') return;
      keepOpen(page, file);
    });
    $effect(() => {
      if (ready) return;
      if (!o) return void (ready = true);
      // The thread is known once the computer's list has come.
      if (!app.shells.has(o.page)) return;
      const k = o;
      o = null;
      ready = true;
      // Only where she has gone nowhere yet: a notice tapped meanwhile, Settings or New thread win.
      if (app.layout === 'computer' || app.settingsTab || app.sheet || app.newOpen || app.view === 'new' || app.view === 'devices') return;
      if (app.layout === 'phone') {
        if (app.pstack.length && app.pstack.at(-1)?.id !== k.page) return;
        if (!app.pstack.length) app.pushPage(k.page, 'thread');
      } else if (app.sel !== k.page || app.view !== 'thread') app.select(k.page, 'thread');
      fs.page = k.page;
      fs.file = k.file;
    });
  });
  return () => {
    clearTimeout(give);
    stop();
  };
}

/** Round 24 (item 5): the phone's layout and the Fold's swap when it folds or unfolds, and the thread's page with
 *  them, which closes its Files page as it goes: the same file is opened again in the new layout, its draft in it.
 *  App.setLayout calls it before it moves. */
export function carryFiles(app: App, was: Layout, to: Layout) {
  if (!fs.page || was === 'computer' || to === 'computer') return;
  const c = { page: fs.page, file: fs.file };
  void tick().then(() => {
    if (app.layout !== to || app.sel !== c.page || fs.page) return;
    fs.page = c.page;
    fs.file = c.file;
  });
}

let pane: Promise<Component<{ id: string }>> | null = null;
let page: Promise<Component<{ id: string }>> | null = null;
let goto: Promise<Component<{ id: string }>> | null = null;
let css: Promise<void> | null = null;
function sheet() {
  return (css ??= import('./files.css?url').then(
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
export const loadPane = () => (pane ??= Promise.all([import('./FilesPane.svelte'), sheet()]).then(([m]) => m.default));
/** The page on a phone and a Fold. */
export const loadPage = () => (page ??= Promise.all([import('./FilesPage.svelte'), sheet()]).then(([m]) => m.default));
/** Go to File's box. */
export const loadGoto = () => (goto ??= Promise.all([import('./GoToFile.svelte'), sheet()]).then(([m]) => m.default));
