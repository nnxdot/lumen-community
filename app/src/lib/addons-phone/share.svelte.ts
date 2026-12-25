// Round 19 (addons-phone): what another app shared to Lumen (the shell's `shell_take_share`, share.rs), and what is
// done with it: the share sheet lists the add-ons' share parts and a plain "Send to a thread"; a pick fills a
// message box (a new thread's or a picked one's) and **sends nothing** (as a link only opens a place).
import type { App } from '../state/app.svelte';
import { handoff } from '../undo/key.svelte';
import { fill, sharedText } from './parts';

import { receiveFiles } from './incoming';
import { attach } from '../state/work.svelte';
type Incoming = { text?: string; subject?: string; token?: string };
export const shared = $state<{ text: string; open: boolean; files: File[] }>({ text: '', open: false, files: [] });

/** The shell said a share waits (`place: "share"`): take it and raise the sheet. */
export async function openShare(app: App, take?: () => Promise<Incoming | null>) {
  const t = take ?? (async () => (await import('@tauri-apps/api/core')).invoke<Incoming | null>('shell_take_share'));
  let got: Incoming | null = null;
  try {
    got = await t();
  } catch {
    got = null;
  }
  const text = sharedText(typeof got?.text === 'string' ? got.text : '', typeof got?.subject === 'string' ? got.subject : '');
  let files:File[]=[];
  if (got?.token) {
    try { files=await receiveFiles(got.token); }
    catch { app.say('Could not read the share. Choose up to 10 images or PDFs totaling 20 MB or less.'); return; }
  }
  if (!text && !files.length) return;
  shared.files=files;
  // Over whatever was open: the sheets and pages before it close.
  app.closeSheet();
  shared.text = text;
  shared.open = true;
}

export function closeShare() {
  shared.open = false;
  shared.files=[];
  shared.text = '';
}

const today = () => new Date().toLocaleDateString('en-GB', { year: 'numeric', month: 'long', day: 'numeric' });

/** Into a new thread's message box (what was typed there before stays, above it). */
export function toNewThread(app: App, prompt: string | null) {
  const text = prompt ? fill(prompt, { shared: shared.text, date: today() }) : shared.text;
  const files=shared.files;
  closeShare();
  if (app.phone) app.pstack = [];
  app.startNew();
  const n = app.newThread;
  if (n && files.length) attach(app,app.newKey ? 'new:'+app.newKey : 'new',files);
  if (n && text) n.text = n.text.trim() ? `${n.text.trimEnd()}\n\n${text}` : text;
}

/** Into a thread's message box: the thread opens with it there, unsent. */
export function toThread(app: App, id: string, prompt: string | null) {
  const s = app.shells.get(id);
  const text = prompt ? fill(prompt, { shared: shared.text, date: today(), threadTitle: s?.title, projectName: app.project(s?.projectId)?.name }) : shared.text;
  const files=shared.files;
  closeShare();
  if (app.phone) {
    app.pstack = [];
    app.pushPage(id, 'thread');
  } else app.select(id, 'thread');
  if (files.length) attach(app,id,files);
  if(text) handoff.draft = { id, text };
}
