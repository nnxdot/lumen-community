// Round 9, lane undo: what the first screen needs of Undo This Turn: the person's message a turn starts at, and the
// prompt handed to the open message box after an undo (Composer takes it once). The rest is undo.svelte.ts.
import type { Entry, NoticeEntry, UserEntry } from '../protocol/types';

/** What starts a turn: her message, or (r26-helpers, C6) the `helpers-told` notice of a wake turn, a turn of its own. */
export type TurnStart = UserEntry | NoticeEntry;

export function startsTurn(e: Entry): e is TurnStart {
  return e.type === 'user' || (e.type === 'notice' && e.notice === 'helpers-told');
}

/** What started the turn an entry belongs to: itself, or the last message of hers (or wake notice) before a reply. */
export function promptOf(entries: Entry[], entryId: string): TurnStart | undefined {
  const i = entries.findIndex((e) => e.id === entryId);
  for (let k = i; k >= 0; k--) {
    const e = entries[k];
    if (startsTurn(e)) return e;
  }
  return undefined;
}

/** The draft to put into the open message box, for the composer of that thread to take once. */
export const handoff = $state<{ draft: { id: string; text: string } | null }>({ draft: null });
