// Round 28 (lane folders, Sam's 105): a thread's Move to folder (its menu: a right click, the Menu key, a long press on
// a phone, where a sub-menu is a sheet of its own) and a folder's own menu. Loaded with the menu (context/items.ts).
import type { App } from '../state/app.svelte';
import type { Act, Entry } from '../context/items';
import { WFD } from '../words-r28-folders';
import { ask, deleteFolder, folderOfThread, foldersOf, lookOf, putIn, takeOut } from './store.svelte';

/** A thread's Move to folder: her folders (its own ticked), New folder…, and Take out of folder. */
export function threadEntry(app: App, id: string): Act {
  const fs = foldersOf(app);
  const now = folderOfThread(app, id);
  const make = () => (ask.v = { k: 'make', ids: [id] });
  if (!fs.length) return { label: WFD.newFolder, icon: 'folder-plus', run: make };
  const sub: Act[] = fs.map((f) => ({ label: f.name, icon: now?.id === f.id ? 'check' : lookOf(f).icon, run: () => (now?.id === f.id ? undefined : putIn(app, f.id, [id]).then((ok) => ok && app.say(WFD.movedIn(f.name)))) }));
  sub.push({ label: WFD.newFolder, icon: 'folder-plus', run: make });
  if (now) sub.push({ label: WFD.takeOut, icon: 'x', run: () => takeOut(app, [id]) });
  return { label: WFD.moveTo, icon: 'folder', sub };
}

/** A folder's own menu (`fd:<id>`). */
export function folderMenu(app: App, fid: string): { title: string; items: Entry[] } {
  const f = foldersOf(app).find((x) => x.id === fid);
  if (!f) return { title: WFD.folder, items: [] };
  return {
    title: f.name,
    items: [
      { label: WFD.rename, icon: 'square-pen', run: () => (ask.v = { k: 'rename', fid }) },
      { label: WFD.changeIcon, icon: 'image', run: () => (ask.v = { k: 'icon', fid }) },
      'sep',
      { label: WFD.delete, icon: 'x', red: true, run: () => deleteFolder(app, fid) },
    ],
  };
}
