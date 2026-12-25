// Completed uploads already live on the engine. Keep only their metadata on this
// device; never reconstruct an upload from text, paths, or a quoted attachment.
import type { Attachment } from '../../protocol/types';
import type { Draft, Work } from '../../state/work.svelte';
import type { InlineReply } from '../../state/inline-reply';
import { imageFormat, marker } from './image-references';

const key = 'lumen.reply-files.v1';
type Saved = { thread: string; entry: string; files: Attachment[] };

function saved(): Saved[] {
  try {
    const list = JSON.parse(localStorage.getItem(key) ?? '[]');
    return Array.isArray(list) ? list.filter(s => s && Array.isArray(s.files)) : [];
  } catch { return []; }
}

export function saveReplyFiles(thread: string, reply?: InlineReply, files: Attachment[] = []) {
  const list = saved();
  const rest = list.filter(s => s.thread !== thread);
  if (reply && files.length) rest.unshift({ thread, entry: reply.id, files });
  else if (rest.length === list.length) return;
  try {
    if (rest.length) localStorage.setItem(key, JSON.stringify(rest.slice(0, 50)));
    else localStorage.removeItem(key);
  } catch { /* Storage unavailable. The in-memory composer still owns the uploads. */ }
}

export function restoreReplyFiles(wk: Work, thread: string, reply: InlineReply) {
  if (wk.drafts.has(thread)) return;
  const prior = saved().find(s => s.thread === thread && s.entry === reply.id);
  if (!prior?.files.length || prior.files.length > 10) return;
  let images = 0;
  const list: Draft[] = [];
  for (const a of prior.files) {
    if (!a || typeof a.id !== 'string' || typeof a.name !== 'string' || typeof a.mime !== 'string' ||
        !Number.isFinite(a.size) || (a.kind !== 'image' && a.kind !== 'file')) continue;
    const d: Draft = $state({key:a.id, name:a.name, mime:a.mime, size:a.size, sent:a.size, attachment:a});
    if (a.kind === 'image') {
      // The draft already contains any markers the person chose to leave in it.
      d.marker = marker(++images, imageFormat(d));
      d.cached = true;
      void wk.picture(a).then(url => { d.thumb = url; }, () => { d.error = 'Remove and reattach ' + a.name; });
    }
    list.push(d);
  }
  wk.drafts.set(thread, list);
}
