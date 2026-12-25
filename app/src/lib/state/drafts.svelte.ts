// Round 25 (lane draft; Sam, 2026-12-05: "visualize new thread as if an actual thread, if left with text on, it should
// look like a draft in the threads/inbox, clearing the text disappears the new thread if nothing was ever sent - wont
// make an actual new thread until an agent actually starts"). New thread opens where threads open; once it has words
// (or a file) it is a draft: a row at the top of the Inbox and the threads list, kept with its words, its choices and
// its files. Cleared, it is gone. Sent, the engine makes the thread and the draft's row gives way to the thread's.
// Several at once, one per New thread typed in. Kept on this device only (the app's own storage, through a restart):
// Sam's decision, 2026-12-05, that drafts stay on the device they were typed on.
import type { App, NewThread } from './app.svelte';
import type { Attachment } from '../protocol/types';
import { WT9 } from '../screens/compose/words-turn';

const KEY = 'lumen.newthread.drafts';
/** More than this many and the oldest go (each is small; the list is one storage item). */
const MOST = 50;

export interface NewDraft {
  key: string;
  n: NewThread;
  /** When it last changed. */
  at: number;
  /** Its files that had finished uploading (the engine keeps them); brought back after a restart. */
  atts?: Attachment[];
}
/** While it is being sent (in memory only): the threads there were before, so the one it makes is known on sight,
 *  and once the engine answered, that thread's id. */
interface Sending {
  seen: Set<string>;
  thread?: string;
}

function load(): NewDraft[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) || '[]');
    if (!Array.isArray(v)) return [];
    return v.filter((d): d is NewDraft => !!d && typeof d === 'object' && typeof d.key === 'string' && !!d.n && typeof d.n === 'object' && typeof d.n.text === 'string' && typeof d.n.agentId === 'string').slice(0, MOST);
  } catch {
    return [];
  }
}

export const drafts = $state<{ list: NewDraft[]; sending: Record<string, Sending> }>({ list: load(), sending: {} });

function save() {
  try {
    localStorage.setItem(KEY, JSON.stringify(drafts.list.filter((d) => !drafts.sending[d.key]?.thread)));
  } catch {
    /* a private window or full storage: kept for this run only */
  }
}

let seq = 0;
/** A new draft's key. */
export const draftKey = () => `d${Date.now().toString(36)}${(seq++).toString(36)}${Math.random().toString(36).slice(2, 6)}`;
/** The composer's key for a draft's files and named mentions (state/work.svelte.ts drafts, mention-kinds). */
export const boxKey = (key: string | null | undefined) => (key ? `new:${key}` : 'new');

/** Whether New thread holds anything worth keeping: words, or files. */
export const hasWords = (n: NewThread | null | undefined, atts = 0) => !!n && (!!n.text.trim() || !!n.attachments?.length || atts > 0);

export function findDraft(key: string | null | undefined): NewDraft | undefined {
  return key ? drafts.list.find((d) => d.key === key) : undefined;
}

/** New thread as it is now, kept under its key: put at the top when it has words or files, gone when it has none.
 *  `atts`: its finished files as the composer has them; left out, the ones already kept stay. */
export function putDraft(key: string, n: NewThread, atts?: Attachment[], now = Date.now()) {
  const i = drafts.list.findIndex((d) => d.key === key);
  const was = i >= 0 ? drafts.list[i] : undefined;
  const files = atts ?? was?.atts ?? [];
  if (!hasWords(n, files.length)) {
    if (i < 0) return;
    drafts.list.splice(i, 1);
    delete drafts.sending[key];
    return save();
  }
  const copy: NewThread = JSON.parse(JSON.stringify(n));
  // Nothing changed (the page drew again): no write, and its place in the list stays.
  if (was && JSON.stringify(was.n) === JSON.stringify(copy) && JSON.stringify(was.atts ?? []) === JSON.stringify(files)) return;
  const d: NewDraft = { key, n: copy, at: now, ...(files.length ? { atts: JSON.parse(JSON.stringify(files)) } : {}) };
  if (i >= 0) drafts.list[i] = d;
  else drafts.list.unshift(d);
  if (drafts.list.length > MOST) drafts.list.length = MOST;
  save();
}

export function dropDraft(key: string | null | undefined) {
  if (!key) return;
  const i = drafts.list.findIndex((d) => d.key === key);
  delete drafts.sending[key];
  if (i < 0) return;
  drafts.list.splice(i, 1);
  save();
}

/** The live New thread kept under its key (its files from the composer's own list, where the caller has them). */
export function syncDraft(app: App, ready?: Attachment[]) {
  const key = app.newKey;
  const n = app.newThread;
  if (!key || !n || drafts.sending[key]) return;
  putDraft(key, n, ready);
}

// ---------- sending ----------
/** It is being sent: the threads there are now, so the one the engine makes is known as soon as its row arrives. */
export function sendingDraft(app: App, key: string) {
  if (!findDraft(key)) return;
  drafts.sending[key] = { seen: new Set(app.shells.keys()) };
}
/** The engine made it: the draft's row stays until the thread's own row is there, then gives way to it. */
export function sentDraft(app: App, key: string, threadId: string) {
  const s = drafts.sending[key];
  if (!s || app.shells.has(threadId)) return dropDraft(key);
  s.thread = threadId;
  save();
}
/** It was not made: the draft is a draft again. */
export function unsentDraft(key: string) {
  delete drafts.sending[key];
}

/** The thread a draft became, once its row is in the lists (sent and answered, or arrived before the answer). */
function became(app: App, d: NewDraft): string | undefined {
  const s = drafts.sending[d.key];
  if (!s) return undefined;
  if (s.thread) return app.shells.has(s.thread) ? s.thread : undefined;
  for (const [id, sh] of app.shells) if (!s.seen.has(id) && sh.agentId === d.n.agentId && (sh.projectId ?? '') === (d.n.projectId ?? '')) return id;
  return undefined;
}

/** The drafts the lists show, newest first: one whose thread has arrived gives way to it (never two rows), and a
 *  project chosen in the list's picker shows only its own. */
export function shownDrafts(app: App, projectIds?: string[] | null): NewDraft[] {
  const out: NewDraft[] = [];
  let gone: string[] | null = null;
  for (const d of drafts.list) {
    if (became(app, d)) {
      if (drafts.sending[d.key]?.thread) (gone ??= []).push(d.key);
      continue;
    }
    if (projectIds && !projectIds.includes(d.n.projectId ?? '')) continue;
    out.push(d);
  }
  // Its thread is here and the engine has answered: it is let go after this frame (no state is written while drawing).
  if (gone) queueMicrotask(() => gone!.forEach(dropDraft));
  return [...out].sort((a, b) => b.at - a.at);
}

/** Whether it is on its way (its row says Starting). */
export const isSending = (key: string) => !!drafts.sending[key];

/** The first line of its words, as a row's title. A recap (`turn.ts` `recap`) is named by what she typed after its
 *  last line ("What to do now: …"), or, before she typed, by the thread it picks up from. */
export function draftTitle(d: NewDraft): string {
  const text = d.n.text.trim();
  const R = WT9.recap;
  const [pre, post] = R.head('\u0000').split('\u0000');
  if (text.startsWith(pre)) {
    const next = R.next.trim();
    const at = text.lastIndexOf(next);
    const typed = at >= 0 ? text.slice(at + next.length).trim().split('\n')[0].trim() : '';
    if (typed) return typed.replace(/\s+/g, ' ');
    const end = text.indexOf(post, pre.length);
    if (end > pre.length) return R.draftTitle(text.slice(pre.length, end));
  }
  const line = text.split('\n').find((l) => l.trim()) ?? '';
  return line.trim().replace(/\s+/g, ' ');
}

/** For tests: everything forgotten, and read again from storage. */
export function reloadDrafts() {
  drafts.list = load();
  drafts.sending = {};
}
