// The command menu's entries for the Files panel (PANELS-03, 05, SHELL-17): the thread's files, Go to File, and its
// folder shown in Finder or File Explorer or opened in a code editor, by the computer the folder is on.
import type { App } from '../../state/app.svelte';
import { goToFile, openFiles } from './open.svelte';
import { withMod } from '../../platform';

type Cmd = { group: string; label: string; icon: string; key?: string; run: () => unknown };

export function filesCommands(app: App, id: string, group: string): Cmd[] {
  if (!app.has('files-panel')) return [];
  const s = app.shells.get(id);
  const m = app.machine(s?.machineId);
  const here = !!m?.self && !app.client;
  const os = m?.os ?? app.os;
  const on = (t: string) => (here || !m ? t : `${t} on ${m.name}`);
  const open = (how: 'reveal' | 'editor') => async () => {
    try {
      await app.engine.call('files.open', { threadId: id, path: '', how });
      if (!here && m) app.say(how === 'reveal' ? `Shown on ${m.name}.` : `Opened on ${m.name}.`);
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    }
  };
  const c: Cmd[] = [
    { group, label: 'Files', icon: 'folder', run: () => openFiles(app, id) },
    { group, label: 'Go to File', icon: 'search', key: app.layout === 'computer' ? withMod(app.os, 'P') : undefined, run: () => setTimeout(() => goToFile(app)) },
  ];
  if (app.layout === 'computer' || !here) {
    c.push({ group, label: on(os === 'mac' ? 'Show the folder in Finder' : os === 'windows' ? 'Show the folder in File Explorer' : 'Show the folder'), icon: 'folder-open', run: open('reveal') });
    c.push({ group, label: on('Open the folder in an editor'), icon: 'square-pen', run: open('editor') });
  }
  return c;
}
