// Round 16, lane ghlinks: what a click on a path a reply names does, and its menu. Loaded when one is first pressed.
//
// On the computer the thread runs on (its own app): a text file inside the thread's folder opens in the Files panel
// at its line; a folder opens in Finder, File Explorer or the file manager; a program is never run by a click (it is
// shown in its folder: Run is in its menu, asked first, naming it); any other file opens with the system's own app.
// On another device (a phone, another computer steering this one): a file inside the thread's folder opens in the
// Files panel through the engine, and nothing runs or opens on the other computer from here.
import type { App } from '../../state/app.svelte';
import { openFiles } from './open.svelte';
import { pathFound, pathHere, type PathFound } from './path-links.svelte';
import { WPA } from './words-paths';

type At = { tid: string; path: string; line?: number; f: PathFound };

function read(app: App, a: HTMLElement): At | null {
  const tid = a.dataset.tid;
  const path = a.dataset.path;
  if (!tid || !path) return null;
  const f = pathFound(tid, path);
  if (!f || f.kind === 'none') return null;
  const line = Number(a.dataset.line) || undefined;
  return { tid, path, line, f };
}

async function open(app: App, at: At, how: 'reveal' | 'app' | 'run') {
  try {
    await app.engine.call('paths.open', { threadId: at.tid, path: at.path, how });
    if (how === 'run') app.say(WPA.ran(nameOf(at.path)));
  } catch (e) {
    app.warn((e as Error)?.message || String(e));
  }
}

export const nameOf = (p: string) => p.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || p;

/** A plain click. */
export function openPathLink(app: App, a: HTMLElement) {
  const at = read(app, a);
  if (!at) return;
  const { f } = at;
  const here = pathHere(app, at.tid);
  if (here) {
    if (f.kind === 'program') return void open(app, at, 'reveal');
    if (f.kind === 'folder') return void open(app, at, 'app');
    if (f.rel && f.text) return openFiles(app, at.tid, f.rel, at.line);
    return void open(app, at, 'app');
  }
  if (f.kind === 'folder' && f.rel !== undefined) return openFiles(app, at.tid);
  if (f.rel) return openFiles(app, at.tid, f.rel, at.line);
}

export type PathItem = { label: string; icon: string; run: () => void; red?: boolean };

/** Its menu: Open in Files, Show in folder, Open with the system or Run…, and Copy path. `askRun` asks first. */
export function pathItems(app: App, a: HTMLElement, askRun: (at: { tid: string; path: string; name: string }) => void): PathItem[] {
  const at = read(app, a);
  const path = a.dataset.path ?? '';
  const copy = { label: WPA.copyPath, icon: 'copy', run: () => (app.copy(path), app.say(WPA.copied)) };
  if (!at) return [copy];
  const here = pathHere(app, at.tid);
  const out: PathItem[] = [];
  if (at.f.rel !== undefined && app.has('files-panel')) out.push({ label: WPA.openInFiles, icon: 'files', run: () => (at.f.kind === 'folder' ? openFiles(app, at.tid) : openFiles(app, at.tid, at.f.rel, at.line)) });
  if (here) {
    const os = app.machine(app.shells.get(at.tid)?.machineId)?.os ?? app.os;
    out.push({ label: WPA.showInFolder(os), icon: 'folder-open', run: () => void open(app, at, 'reveal') });
    if (at.f.kind === 'program') out.push({ label: WPA.run, icon: 'play', red: true, run: () => askRun({ tid: at.tid, path: at.path, name: nameOf(at.path) }) });
    else out.push({ label: WPA.openWithSystem, icon: 'external-link', run: () => void open(app, at, 'app') });
  }
  out.push(copy);
  return out;
}

/** Run, after she said yes to the question that names it. */
export function runPath(app: App, tid: string, path: string) {
  const f = pathFound(tid, path);
  if (!f || f.kind !== 'program') return app.warn(WPA.notHere);
  void open(app, { tid, path, f }, 'run');
}
