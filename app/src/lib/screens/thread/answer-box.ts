// Round 10 (lane r10-thread): the message box as a request's "what to do instead" (Sam's locked screen, 2026-11-26:
// "Or tell <agent> what to do instead…", "Sending it answers the request"). On a computer, while a request waits in
// the thread on screen, what is sent from the box denies it with those words as its note, the call the request's own
// field made (state/cards-req.svelte.ts denyWith); it is not queued as a message. With an empty box nothing is sent.
// A thread can hold several requests at once (the engine keeps them in the order they came); the words answer the
// oldest, the one the thread shows. A plan waiting is sent back with the words as its changes. Round 14 (lane
// r14-phone, Sam's 14): a phone and the Fold too, where the request's own field went.
import type { RequestPending } from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import { denyWith } from '../../state/cards-req.svelte';
import { notes } from './records.svelte';

/** The request the box answers now, if any: the oldest waiting in this thread, not yet answered. An add-on's request
 *  (ADDONS.md §1.4) is never one: the engine takes only Allow or Deny for it, so the box sends as it would without it. */
export function waitingRequest(app: App, id: string): RequestPending | undefined {
  if (app.detail?.id !== id || app.answers.has(id)) return undefined;
  const p = app.detail.pending[0];
  return p?.type === 'request' && !p.addon ? p : undefined;
}

/** Round 19 (addfix): an add-on's request waiting in this thread, which the box does not answer. */
export function addonRequest(app: App, id: string): RequestPending | undefined {
  if (app.detail?.id !== id || app.answers.has(id)) return undefined;
  return app.detail.pending.find((p): p is RequestPending => p.type === 'request' && !!p.addon);
}

/** Denies `pd` with `words` as its note. True once the engine took it. */
export async function answerWithWords(app: App, id: string, pd: RequestPending, words: string): Promise<boolean> {
  const w = words.trim();
  if (!w) return false;
  notes.set(pd.id, w);
  await denyWith(app, id, pd, w);
  const ok = app.answers.get(id)?.pending?.id === pd.id;
  if (!ok) notes.delete(pd.id);
  return ok;
}
