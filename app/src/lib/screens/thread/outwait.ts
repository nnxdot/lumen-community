// Round 26 (item 11, with lane composer's outbox): an answer to a request that waits for an away computer is an
// outbox entry, `method: 'pending.answer'`, keyed by `params.id` (the request's id), with `what`, `state`, `maybe`,
// `why`; Cancel is `away.outbox.cancel(sid)`. Read here only; the outbox is lane composer's (offline/).
import type { OutWaiting } from '../../state/app.svelte';
import type { RequestPending, Scope } from '../../protocol/types';

export type AnswerWaits = OutWaiting & { params?: { id?: unknown; decision?: unknown; scope?: unknown }; made?: number };

/** The answers that wait in this thread's outbox (guarded: an outbox without these names gives none). */
export function answersWaiting(away: { waitingIn?: (threadId: string) => OutWaiting[] } | null | undefined, threadId: string): AnswerWaits[] {
  const all = (away?.waitingIn?.(threadId) ?? []) as AnswerWaits[];
  // Questions use pending.answer too. Only an explicit decision belongs in
  // the approval history, even during the brief online "sending" state.
  return all.filter((x) => x.method === 'pending.answer' && typeof x.params?.id === 'string'
    && (x.params.decision === 'allow' || x.params.decision === 'deny'));
}

export const answerId = (w: AnswerWaits) => (typeof w.params?.id === 'string' ? w.params.id : '');

/** The receipt record of an answer that waits, where no answer of this run made one (a second visit, a restart): the
 *  request as the thread still has it, else what the outbox says it was. */
export function waitingRecord(w: AnswerWaits, pending: readonly { id: string; type: string }[]): { pd: RequestPending; text: string; no: boolean; scope?: Scope; at?: number } {
  const id = answerId(w);
  const asked = pending.find((p) => p.id === id && p.type === 'request') as RequestPending | undefined;
  const pd: RequestPending = asked ?? ({ type: 'request', id, at: w.made ?? 0, tool: 'other', title: w.what ?? '', scopes: ['once'] } as unknown as RequestPending);
  const scope = typeof w.params?.scope === 'string' ? (w.params.scope as Scope) : undefined;
  return { pd, text: '', no: w.params?.decision === 'deny', ...(scope ? { scope } : {}), ...(w.made ? { at: w.made } : {}) };
}
