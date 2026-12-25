import type { Entry } from '../../protocol/types';

// No inference request or cross-thread history. Ask a question about the most recent
// completed reply, never suggest approving a request or running a command.
export function followUp(entries: readonly Entry[]) {
  const last = entries.at(-1);
  if (last?.type !== 'agent' || last.state !== 'done' || !last.text.trim()) return;
  const tail = last.text.slice(-1600);
  const subject = tail.match(/`([\w.-]{1,48}\.[a-z]{1,8})`/i)?.[1];
  let text = 'What would you recommend as the next step?';
  if (/\b(?:failed|failure|error|blocked|exception)\b/i.test(tail)) text = 'What caused the problem, and what would fix it?';
  else if (/\b(?:options?|alternatives?|prefer|choose)\b/i.test(tail)) text = 'Which option would you recommend and why?';
  else if (subject) text = 'How can I verify the changes in ' + subject + '?';
  else if (/\b(?:changed|fixed|implemented|updated|added)\b/i.test(tail)) text = 'How can I verify these changes?';
  else if (/\b(?:plan|steps|approach)\b/i.test(tail)) text = 'What risks should we consider before starting?';
  else if (/\?\s*$/.test(tail)) text = 'What would you suggest and why?';
  return { id: last.id, text };
}

export function sendWindow(finish: () => void, delay = 5000) {
  let active = true;
  const timer = setTimeout(() => {
    if (!active) return;
    active = false;
    finish();
  }, delay);
  return () => {
    active = false;
    clearTimeout(timer);
  };
}

export function moveOn(ok: boolean, thread: string, selected: string | null, busy: boolean, next: (id: string) => string | undefined) {
  return ok && selected === thread && !busy ? next(thread) : undefined;
}
