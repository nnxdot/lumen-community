// Round 10 (lane r10-thread): an answered request stays in its thread as a quiet record (what was asked, what she
// chose), for as long as the app is open. The engine keeps no entry for a request's answer (PROTOCOL.md pending.answer:
// "A request's answer adds no entry"), so after a restart the record is gone and the turn's own steps say what ran.
import { SvelteMap } from 'svelte/reactivity';
import type { RequestPending, Scope } from '../../protocol/types';

export interface ReqRec {
  pd: RequestPending;
  /** What was decided, in the words the answer was told in ("Allowed once. Codex carries on."). */
  text: string;
  /** A denial, a plan sent back: drawn without the tick. */
  no: boolean;
  /** The words she sent with a Deny from the message box. */
  note?: string;
  /** Round 26 (item 11): how far an Allow reaches ("Once", "Always, this thread"), and when she answered. */
  scope?: Scope;
  at?: number;
  /** Its "Always" was taken back (Undo): it reads as once. */
  undone?: boolean;
}

/** By thread, oldest first; at most 50 kept for each. */
export const records = new SvelteMap<string, ReqRec[]>();
/** The words sent with a Deny, by the request they answered, until its record is made. */
export const notes = new Map<string, string>();

export function keep(threadId: string, r: ReqRec) {
  const list = records.get(threadId) ?? [];
  if (list.some((x) => x.pd.id === r.pd.id)) return;
  const note = notes.get(r.pd.id);
  notes.delete(r.pd.id);
  records.set(threadId, [...list, { ...r, ...(note ? { note } : {}), at: r.at ?? Date.now() }].slice(-50));
}

/** Round 26 (item 11): an answer that waited and was cancelled was never given: its record goes. */
export function drop(threadId: string, pdId: string) {
  const list = records.get(threadId);
  if (list?.some((x) => x.pd.id === pdId)) records.set(threadId, list.filter((x) => x.pd.id !== pdId));
}

/** Round 26 (item 11): an "Always" taken back with Undo: its record says so. */
export function undone(threadId: string, pdId: string) {
  const list = records.get(threadId);
  if (list) records.set(threadId, list.map((x) => (x.pd.id === pdId ? { ...x, scope: 'once' as Scope, undone: true } : x)));
}
