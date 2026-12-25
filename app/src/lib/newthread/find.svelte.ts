// Find in a thread (audit THREAD-18): which thread's find is open, what it looks for, and the conversation's own way to
// bring an entry into view (Conversation sets `reveal` while it is on screen, as it does `view.toEnd`).
import type { Entry } from '../protocol/types';

export const find = $state({ open: false, threadId: '', query: '', at: 0 });
export const findView: { reveal: ((entryId: string) => boolean) | null } = { reveal: null };

/** The words of an entry find looks in: what was said, and an agent's steps (their titles, commands and output). */
export function entryText(e: Entry): string {
  if (e.type === 'user') return e.text;
  if (e.type !== 'agent') return '';
  const steps = e.steps.map((s) => [s.title, s.path, s.command, s.detail, ...(s.output ?? [])].filter(Boolean).join('\n'));
  return [e.text, ...steps].join('\n');
}
/** The entries that hold the words, oldest first. */
export function matching(entries: Entry[], query: string): string[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const out: string[] = [];
  for (const e of entries) if ((e.type === 'user' || e.type === 'agent') && entryText(e).toLowerCase().includes(q)) out.push(e.id);
  return out;
}
export function openFind(threadId: string) {
  if (find.threadId !== threadId) find.query = '';
  find.threadId = threadId;
  find.open = true;
  find.at = -1;
}
