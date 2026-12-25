// Round 28 (lane folders, Sam's 105): `?folders=demo` starts the browser's world with three folders of its own threads,
// for the pictures. Small and without the icon table, so MockEngine can seed it before its first snapshot.
import type * as P from '../../protocol/types';
import { folderEntry } from '../../folders/rules';
import type { World } from './world';

/** `?folders=demo`: three folders of the world's own threads, for the pictures. */
export function demoFolders(w: World, s: P.Settings): P.Settings {
  if (typeof location === 'undefined' || new URLSearchParams(location.search).get('folders') !== 'demo') return s;
  const ids = w.threads.filter((t) => !t.shell.archived).map((t) => t.shell.id);
  if (ids.length < 6) return s;
  s.threadFolders = [
    { id: 'certael', name: 'Certael launch', threads: ids.slice(0, 3) },
    { id: 'nightly', name: 'Nightly builds', icon: 'pj-server', threads: ids.slice(5, 9) },
    { id: 'meters', name: 'Lumen meters', icon: 'star', threads: ids.slice(10, 12) },
  ];
  s.listOrders = { threads: [folderEntry('certael'), ids[3], ids[4], folderEntry('nightly')], inbox: [folderEntry('certael'), ids[3], folderEntry('nightly')] };
  return s;
}

/** The world's settings seeded with the demo folders when the address asks (the defaults are mock/settings.ts's). */
export function seedFolders(w: World) {
  if (!w.settings) {
    const s = demoFolders(w, { defaultModels: {}, defaultEfforts: {}, defaultAccess: 'acceptEdits', defaultWorktree: false });
    if (s.threadFolders) w.settings = s;
  }
}
