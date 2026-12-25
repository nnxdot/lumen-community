// Round 28 (lane folders, Sam's 105): where her folders are kept and how she changes them. With an engine that keeps
// them (feature `thread-folders`), in her settings there (`threadFolders`), so they survive a restart and every device
// connected to that computer has them, as list-order does; with one that doesn't, on this device only. A change shows
// at once and is taken back if the engine refuses it. Whether a folder is open is this device's own, kept here.
import type { App } from '../state/app.svelte';
import type { ThemeFolders, ThreadFolder } from '../protocol/types-folders';
import type { GPlace } from '../inbox/grouping';
import { herOrder, setHerOrder } from '../inbox/order.svelte';
import { folderEntry, folderName, tidyFolders, withoutGone } from './rules';
import { WFD } from '../words-r28-folders';

const KEY = 'lumen.threadFolders';
const OPEN = 'lumen.folderOpen';
function read<T>(k: string, ok: (v: unknown) => T | null, none: T): T {
  try {
    const v = typeof localStorage !== 'undefined' ? localStorage.getItem(k) : null;
    return (v && ok(JSON.parse(v))) || none;
  } catch {
    return none;
  }
}
function write(k: string, v: unknown) {
  try {
    localStorage.setItem(k, JSON.stringify(v));
  } catch {
    /* a page with no storage keeps it for this visit only */
  }
}
const here = $state<{ f: ThreadFolder[]; open: Record<string, boolean> }>({
  f: read(KEY, (v) => {
    const t = tidyFolders(v);
    return typeof t === 'string' ? null : t;
  }, [] as ThreadFolder[]),
  open: read(OPEN, (v) => (v && typeof v === 'object' ? (v as Record<string, boolean>) : null), {}),
});

const kept = (app: App) => app.has('thread-folders') && !!app.settings;
const NONE: readonly ThreadFolder[] = [];

/** Her folders, in the order she made them. */
export function foldersOf(app: App): readonly ThreadFolder[] {
  return (kept(app) ? app.settings!.threadFolders : here.f) ?? NONE;
}
/** The folder a thread is in, if any. */
export function folderOfThread(app: App, id: string): ThreadFolder | undefined {
  return foldersOf(app).find((f) => f.threads.includes(id));
}

/** What the folders' dialogs ask (folders/FolderHost.svelte draws it): a new folder's name for threads (and where it
 *  goes in a place's order), a folder's new name, its icon. */
export type FolderAsk = { k: 'make'; ids: string[]; at?: { place: GPlace; order: string[] } } | { k: 'rename'; fid: string } | { k: 'icon'; fid: string };
export const ask = $state<{ v: FolderAsk | null }>({ v: null });

/** Whether a folder is open on this device (a new one starts closed, one made by a drop open). */
export const isOpen = (fid: string) => here.open[fid] === true;
/** Every folder's open or closed on this device (a list's derived reads it to follow it). */
export const openState = (): Readonly<Record<string, boolean>> => here.open;
/** Motion's cues: the folder just opened (its threads come in), the folder a thread just went into (its tile nods). */
export const fx = $state<{ opened: string | null; at: number; got: string | null }>({ opened: null, at: 0, got: null });
export function setOpen(fid: string, open: boolean) {
  here.open = { ...here.open, [fid]: open };
  write(OPEN, here.open);
  if (open) {
    fx.opened = fid;
    fx.at = performance.now();
  }
}
/** A just-opened folder's thread comes in with motion (only in the moment it opened, not when scrolled to later). */
export const arriving = (fid: string) => fx.opened === fid && performance.now() - fx.at < 400;
let gotTimer: ReturnType<typeof setTimeout> | undefined;
function nod(fid: string) {
  fx.got = fid;
  clearTimeout(gotTimer);
  gotTimer = setTimeout(() => (fx.got = null), 420);
}

// The theme's defaults (THEMES.md, `folders`): read from the look on the page, once the looks are loaded (Host loads
// them at the start; asking here only waits for that).
const look = $state<{ m: typeof import('../theme/looks.svelte') | null }>({ m: null });
let asked = false;
export function themeFolders(): ThemeFolders | undefined {
  if (!asked) {
    asked = true;
    void import('../theme/looks.svelte').then((m) => (look.m = m));
  }
  return look.m?.looks.shown.theme.folders;
}
/** A new folder's name: the theme's, else Lumen's. */
export const newName = () => folderName(themeFolders()?.name) ?? WFD.newName;
/** What a folder wears: its picture, else its icon, else the theme's picture or icon, else the folder. */
export function lookOf(f: Pick<ThreadFolder, 'icon' | 'picture'>, open = false): { picture?: string; icon: string } {
  if (f.picture) return { picture: f.picture, icon: 'folder' };
  if (f.icon) return { icon: f.icon };
  const t = themeFolders();
  if (t?.picture) return { picture: t.picture, icon: 'folder' };
  return { icon: t?.icon ?? (open ? 'folder-open' : 'folder') };
}

function newId(fs: readonly ThreadFolder[]) {
  for (;;) {
    const b = new Uint8Array(10);
    crypto.getRandomValues(b);
    const id = 'f' + [...b].map((x) => 'abcdefghijklmnopqrstuvwxyz0123456789'[x % 36]).join('');
    if (!fs.some((f) => f.id === id)) return id;
  }
}

/** Her folders from now on; true when kept. */
export async function setFolders(app: App, next: ThreadFolder[]): Promise<boolean> {
  if (!kept(app)) {
    here.f = next;
    write(KEY, next);
    // As the engine does: a gone folder's entry leaves her order.
    for (const p of ['inbox', 'threads'] as const) {
      const o = herOrder(app, p);
      const w = withoutGone(o ? [...o] : undefined, next);
      if (o && w && w.length !== o.length) await setHerOrder(app, p, w);
    }
    return true;
  }
  const before = app.settings!.threadFolders;
  app.settings = { ...app.settings!, threadFolders: next };
  try {
    const r = await app.engine.call('settings.set', { threadFolders: next });
    app.settings = r.settings;
    return true;
  } catch (e) {
    if (app.settings) app.settings = { ...app.settings, threadFolders: before };
    app.fail(e);
    return false;
  }
}

/** Every folder with `ids` taken out, then put into `into` at `at` (its end where not given). */
export function withThreads(fs: readonly ThreadFolder[], ids: readonly string[], into: string | null, at?: number): ThreadFolder[] {
  return fs.map((f) => {
    const rest = f.threads.filter((t) => !ids.includes(t));
    if (f.id !== into) return rest.length === f.threads.length ? f : { ...f, threads: rest };
    const i = at === undefined ? rest.length : Math.max(0, Math.min(rest.length, at - f.threads.slice(0, at).filter((t) => ids.includes(t)).length));
    return { ...f, threads: [...rest.slice(0, i), ...ids, ...rest.slice(i)] };
  });
}

/** A new folder holding `ids`, sitting in each place where the first of them was (or at the top). Its id. */
export async function makeFolder(app: App, ids: readonly string[], name: string, opts: { open?: boolean; at?: { place: GPlace; order: string[] } } = {}) {
  const fs = foldersOf(app);
  const id = newId(fs);
  const f: ThreadFolder = { id, name: folderName(name) ?? newName(), threads: [] };
  if (opts.open) setOpen(id, true);
  const ok = await setFolders(app, withThreads([...fs, f], ids, id));
  if (!ok) return null;
  for (const p of ['inbox', 'threads'] as const) {
    const given = opts.at?.place === p ? opts.at.order : herOrder(app, p);
    const o = given ? [...given] : [];
    const first = ids.find((x) => o.includes(x));
    if (first === undefined) continue;
    o.splice(o.indexOf(first), 0, folderEntry(id));
    await setHerOrder(app, p, o);
  }
  return id;
}

export async function putIn(app: App, fid: string, ids: readonly string[], at?: number) {
  nod(fid);
  return setFolders(app, withThreads(foldersOf(app), ids, fid, at));
}
export async function takeOut(app: App, ids: readonly string[]) {
  return setFolders(app, withThreads(foldersOf(app), ids, null));
}
export async function renameFolder(app: App, fid: string, name: string) {
  const n = folderName(name);
  if (!n) return false;
  return setFolders(app, foldersOf(app).map((f) => (f.id === fid ? { ...f, name: n } : f)));
}
/** Its icon (undefined: the theme's) or its picture (undefined: none). */
export async function setLook(app: App, fid: string, look: { icon?: string | null; picture?: string | null }) {
  return setFolders(
    app,
    foldersOf(app).map((f) => {
      if (f.id !== fid) return f;
      const g = { ...f };
      if (look.icon !== undefined) {
        if (look.icon) g.icon = look.icon;
        else delete g.icon;
      }
      if (look.picture !== undefined) {
        if (look.picture) g.picture = look.picture;
        else delete g.picture;
      }
      return g;
    }),
  );
}
/** The folder goes; its threads go back to the list, never deleted. Undo puts it back as it was, where it was. */
export async function deleteFolder(app: App, fid: string) {
  const fs = foldersOf(app);
  const at = fs.findIndex((f) => f.id === fid);
  if (at < 0) return;
  const f = fs[at];
  const orders = { inbox: herOrder(app, 'inbox'), threads: herOrder(app, 'threads') };
  if (!(await setFolders(app, fs.filter((x) => x.id !== fid)))) return;
  app.say(WFD.deleted(f.name, f.threads.length), async () => {
    const now = foldersOf(app);
    const back = [...now.slice(0, at), { ...f, threads: f.threads.filter((t) => !now.some((x) => x.threads.includes(t))) }, ...now.slice(at)];
    if (!(await setFolders(app, back))) return;
    for (const p of ['inbox', 'threads'] as const) if (orders[p]) await setHerOrder(app, p, [...orders[p]!]);
  });
}

/** Her picture made small enough to keep: a square of 96 px, as WebP (else PNG, else JPEG), at most 48 KB. */
export async function shrinkPicture(file: Blob): Promise<string | null> {
  let bmp: ImageBitmap;
  try {
    bmp = await createImageBitmap(file);
  } catch {
    return null;
  }
  const side = 96;
  const c = document.createElement('canvas');
  c.width = c.height = side;
  const g = c.getContext('2d');
  if (!g) return null;
  const s = Math.min(bmp.width, bmp.height);
  g.drawImage(bmp, (bmp.width - s) / 2, (bmp.height - s) / 2, s, s, 0, 0, side, side);
  bmp.close?.();
  for (const [type, q] of [['image/webp', 0.86], ['image/png', undefined], ['image/jpeg', 0.8], ['image/jpeg', 0.6]] as const) {
    const d = c.toDataURL(type, q);
    if (d.startsWith(`data:${type};base64,`) && d.length <= 48 * 1024) return d;
  }
  return null;
}
