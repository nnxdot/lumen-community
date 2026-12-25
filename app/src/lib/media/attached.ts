// A message's attached pictures opened in the viewer (THREAD-13), the one pressed first and the message's others a key
// away. Small: the viewer and its reading load when one is opened.
import type { App } from '../state/app.svelte';
import type { Attachment } from '../protocol/types';
import { knownShell } from '../shell/index';

/** Only offer general file saving with a native file picker or a browser download. */
export const canSaveFiles = () => !!knownShell?.saveBytes || !(typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window);

/** Saves a copy of a message's attached file where the person chooses. */
export async function saveAttached(app: App, a: Attachment) {
  const [{ attachmentShown }, { saveBlob }] = await Promise.all([import('./files'), import('./actions')]);
  const s = await attachmentShown(app, a).catch(() => null);
  if (s) await saveBlob(app, a.name, s.blob);
  else app.warn((await import('./words-media')).WM.notSaved);
}

export async function openAttached(app: App, list: Attachment[], a: Attachment, thread = app.detail?.id) {
  const [{ openViewer }, { attachmentShown }] = await Promise.all([import('./view.svelte'), import('./files')]);
  const pics = list.filter((x) => x.kind === 'image');
  const shown = pics.includes(a) ? pics : [a];
  openViewer(
    app,
    shown.map((x) => ({ key: 'a:' + x.id, name: x.name, size: x.size, thread, load: () => attachmentShown(app, x) })),
    Math.max(0, shown.indexOf(a)),
  );
}
