// What can be done with a picture (THREAD-13; the current Lumen's PictureActions.kt): copy it, save it, open it in its
// own app, share it, attach it to the message being written, mark it up. Each is offered only where it works here:
// Open needs the app on the very computer the picture is on (and never for an SVG, whose app may be a browser);
// Share needs a system that shares files from a page; Attach needs the thread's computer to take attachments. What
// is not offered is absent, never a key that does nothing.
import type { App } from '../state/app.svelte';
import { knownShell } from '../shell/index';
import { attach } from '../state/work.svelte';
import type { Shown } from './files';
import { WM } from './words-media';

export type Can = { copy: boolean; save: boolean; open: boolean; share: boolean; attach: boolean; markup: boolean };

const inApp = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export function can(app: App, s: Shown | null, thread: string | undefined): Can {
  const picture = !!s && s.mime.startsWith('image/');
  const shell = knownShell;
  const sh = thread ? app.shells.get(thread) : undefined;
  const here = !!sh && !!app.machine(sh.machineId)?.self;
  let share = false;
  try {
    share = !!s && typeof navigator.canShare === 'function' && navigator.canShare({ files: [file(s)] });
  } catch {
    share = false;
  }
  return {
    copy: picture && (!!shell?.copyPng || (typeof ClipboardItem !== 'undefined' && !!navigator.clipboard?.write)),
    save: !!s && (!!shell?.saveBytes || !inApp() || (picture && share)),
    open: !!s && !!s.path && here && s.mime !== 'image/svg+xml' && !!shell?.openPicture,
    share,
    attach: picture && !!thread && app.has('attachments') && !!sh,
    markup: picture,
  };
}

export const file = (s: Shown, name = s.name) => new File([s.blob], name || 'picture', { type: s.blob.type || s.mime });

/** The picture as a PNG (what a clipboard takes): drawn once on a canvas when it is another kind. */
export async function png(s: Shown): Promise<Blob> {
  if (s.blob.type === 'image/png') return s.blob;
  const img = await loaded(s.url);
  const c = document.createElement('canvas');
  c.width = img.naturalWidth || 1024;
  c.height = img.naturalHeight || 768;
  c.getContext('2d')!.drawImage(img, 0, 0, c.width, c.height);
  return new Promise((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error('no png'))), 'image/png'));
}
export function loaded(url: string): Promise<HTMLImageElement> {
  return new Promise((ok, no) => {
    const i = new Image();
    i.onload = () => ok(i);
    i.onerror = () => no(new Error('no picture'));
    i.src = url;
  });
}

export async function copyPicture(app: App, s: Shown) {
  try {
    if (knownShell?.copyPng) {
      await knownShell.copyPng(new Uint8Array(await (await png(s)).arrayBuffer()));
    } else {
      // WebKit needs the write within the tap, before conversion yields to the event loop.
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': s.blob.type === 'image/png' ? s.blob : png(s) })]);
    }
    app.say(WM.copied);
  } catch {
    app.warn(WM.notCopied);
  }
}

export async function saveBlob(app: App, name: string, blob: Blob) {
  try {
    const shell = knownShell;
    if (shell?.saveBytes) {
      const ok = await shell.saveBytes(name, new Uint8Array(await blob.arrayBuffer()), blob.type);
      if (ok) app.say(WM.saved);
      return ok;
    }
    if (inApp()) {
      // On iOS the system sheet offers Save to Files and Save Image.
      const files = [new File([blob], name || 'picture', { type: blob.type })];
      if (!navigator.canShare?.({ files })) throw new Error('Cannot share file');
      try { await navigator.share({ files }); }
      catch (e) { if (!(e instanceof DOMException && e.name === 'AbortError')) throw e; }
      return false; // No confirmation of a save from a share sheet.
    }
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    return true;
  } catch {
    app.warn(WM.notSaved);
    return false;
  }
}

export async function openInApp(app: App, s: Shown) {
  const ok = s.path ? await knownShell?.openPicture?.(s.path).catch(() => false) : false;
  if (!ok) app.warn(WM.notOpened);
}

export async function sharePicture(s: Shown) {
  try {
    await navigator.share({ files: [file(s)] });
  } catch {
    /* closed, or refused: the system said so itself */
  }
}

/** Puts the picture with the message being written in its thread, as a file the person attached would be. */
export function attachTo(app: App, thread: string, blob: Blob, name: string, words = WM.attached) {
  if (!app.has('attachments')) return app.warn(WM.noAttach);
  attach(app, thread, [new File([blob], name, { type: blob.type || 'image/png' })]);
  app.say(words);
}
