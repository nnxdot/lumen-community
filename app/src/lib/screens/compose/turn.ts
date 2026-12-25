// Round 9, lane turnui: what the composer does beyond typing and sending (docs/reports/R9-TURNUI.md). Earlier
// prompts for ↑ and ↓ (THREAD-41), a long paste as a file (THREAD-40), the draft sent in a new thread (THREAD-45),
// and a long thread's fresh start with a recap (THREAD-44). Lumen's own behaviour, in Lumen Next's terms:
// Compose/shared/.../ui/composer/Composer.kt (promptHistory, LONG_PASTE) and ui/thread/FreshThread.kt.
import { splitReply } from '../../state/inline-reply';
import type { App, NewThread } from '../../state/app.svelte';
import type { Access, AgentEntry, Entry, ThreadShell, UserEntry } from '../../protocol/types';
import { WT9 } from './words-turn';

/** A paste of this many bytes or more goes as a text file (Lumen's AttachmentFiles.LONG_PASTE). */
export const LONG_PASTE = 32 * 1024;

/** What the person sent in this thread, newest first, each once (at most 100). */
export function earlier(app: App, id: string): string[] {
  const d = app.detail?.id === id ? app.detail : null;
  if (!d) return [];
  const out: string[] = [];
  for (let i = d.entries.length - 1; i >= 0 && out.length < 100; i--) {
    const e = d.entries[i];
    if (e.type !== 'user') continue;
    const { text } = splitReply(e.text);
    if (text.trim() && !out.includes(text)) out.push(text);
  }
  return out;
}

/** The paste as a file when it is long enough to be one: ".log" when it has more than 100 lines, else ".txt". */
export function pastedFile(text: string): File | null {
  const bytes = new TextEncoder().encode(text).length;
  if (bytes < LONG_PASTE) return null;
  let lines = 0;
  for (const l of text.split('\n')) if (l.trim() && ++lines > 100) break;
  return new File([text], lines > 100 ? WT9.pasteLog : WT9.pasteName, { type: 'text/plain' });
}

/** A new thread's choices taken from this one: its project (or computer), agent, model, effort and level. Full
 *  access is never carried over by itself (as New thread's remembered choices, state/newpick.ts): the default. */
export function startsLike(app: App, s: ThreadShell, text: string, attachments?: string[]): NewThread {
  const access: Access = s.access === 'fullAccess' ? (app.settings?.defaultAccess ?? 'acceptEdits') : s.access;
  return {
    ...(s.projectId ? { projectId: s.projectId } : { machineId: s.machineId }),
    agentId: s.agentId,
    ...(s.model ? { model: s.model } : {}),
    ...(s.effort ? { effort: s.effort } : {}),
    access: access === 'fullAccess' ? 'acceptEdits' : access,
    text,
    ...(attachments?.length ? { attachments } : {}),
    // Already chosen: New thread's remembered choices for the project are not put over these.
    picked: s.projectId ?? '',
  };
}

/** THREAD-45: the words as the first message of a new thread like this one. What was in New thread stays there. */
export async function sendInNew(app: App, id: string, text: string, attachments: string[]): Promise<boolean> {
  const s = app.shells.get(id);
  if (!s || !text) return false;
  const kept = app.newThread;
  const keptKey = app.newKey;
  // Round 25: sent at once, so it is never a draft; the one being written stays as it was.
  app.newKey = null;
  app.newThread = startsLike(app, s, text, attachments);
  await app.create();
  const ok = !app.newThread;
  app.newThread = kept;
  app.newKey = keptKey;
  return ok;
}

// ---------- THREAD-44: a long thread's fresh start ----------

/** Past this share of the context window, or this many messages, a thread counts as long (Lumen's numbers). */
export const FRESH_SHARE = 0.6;
export const FRESH_MESSAGES = 60;
export type FreshChoice = 'ask' | 'recap' | 'off';
const CHOICE = 'lumen.fresh.project';
const DISMISSED = 'lumen.fresh.dismissed';

function read<T>(key: string, empty: T): T {
  try {
    const v = JSON.parse(localStorage.getItem(key) || 'null');
    return v && typeof v === 'object' ? (v as T) : empty;
  } catch {
    return empty;
  }
}
function write(key: string, v: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(v));
  } catch {
    /* a private window: nothing is kept */
  }
}
/** Each project's choice, kept on this device. */
export function freshChoice(projectId: string | undefined): FreshChoice {
  const v = read<Record<string, FreshChoice>>(CHOICE, {})[projectId ?? ''];
  return v === 'recap' || v === 'off' ? v : 'ask';
}
export function setFreshChoice(projectId: string | undefined, c: FreshChoice) {
  const all = read<Record<string, FreshChoice>>(CHOICE, {});
  all[projectId ?? ''] = c;
  write(CHOICE, all);
}
/** Threads whose strip was put away (the newest 200). */
export function freshDismissed(id: string) {
  return read<string[]>(DISMISSED, []).includes(id);
}
export function dismissFresh(id: string) {
  const all = read<string[]>(DISMISSED, []).filter((x) => x !== id);
  all.push(id);
  write(DISMISSED, all.slice(-200));
}

/** Whether a thread is long: its context past 60% where the engine says, or 60 messages. */
export function isLong(s: ThreadShell | undefined, entries: Entry[]): boolean {
  if (s?.context && s.context.size > 0 && s.context.used / s.context.size >= FRESH_SHARE) return true;
  let n = 0;
  for (const e of entries) if ((e.type === 'user' || e.type === 'agent') && ++n >= FRESH_MESSAGES) return true;
  return false;
}

const clip = (t: string, size = 600) => (t.length <= size ? t : t.slice(0, size).replace(/\s+\S*$/, '') + '…');
/** The end of the last answer, from a paragraph's start: where it got to, not how. */
function tail(t: string, size = 900) {
  if (t.length <= size) return t;
  const cut = t.slice(-size);
  const p = cut.indexOf('\n\n');
  return '…' + (p >= 0 && p < size / 2 ? cut.slice(p + 2) : cut.replace(/^\S*\s/, ''));
}

/** What a new thread needs to know of this one, taken from it, not written by a model: what it was for (the first
 *  message), what was asked lately, and where the last answer left off. It goes into New thread's box, to edit. */
export function recap(title: string, entries: Entry[]): string {
  const asks = entries.filter((e): e is UserEntry => e.type === 'user' && !!e.text.trim());
  const first = asks[0] ? clip(asks[0].text.trim()) : '';
  const recent = asks.slice(1).slice(-3).map((e) => e.text.trim().split('\n')[0].slice(0, 160));
  const last = [...entries].reverse().find((e): e is AgentEntry => e.type === 'agent' && !!e.text.trim());
  const R = WT9.recap;
  let out = R.head(title) + '\n';
  if (first) out += `\n${R.for}\n${first}\n`;
  if (recent.length) out += `\n${R.since}\n${recent.map((r) => '- ' + r).join('\n')}\n`;
  if (last) out += `\n${R.got}\n${tail(last.text.trim())}\n`;
  return out + '\n' + R.next;
}

/** THREAD-44: New thread, on the same project and agent, with the recap in its box when asked. */
export function startFresh(app: App, id: string, withRecap: boolean) {
  const s = app.shells.get(id);
  if (!s) return;
  const entries = app.detail?.id === id ? app.detail.entries : [];
  // Round 25: opened where threads open, its own draft once it has words (the recap is words: it is kept at once); the
  // box is focused with the caret after the recap's last line (NewThreadPane, NewPage).
  app.openNew(startsLike(app, s, withRecap ? recap(s.title, entries) : ''));
}
