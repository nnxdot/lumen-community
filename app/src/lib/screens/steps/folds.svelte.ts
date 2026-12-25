// Round 26 (item 4, fix 3): what she opened or folded in a thread's replies, kept by thread while the app runs (as
// the edits' changes are, Steps.svelte OPENED), not in the row: the conversation unmakes rows far outside the view,
// so a fold kept in the row was forgotten when she scrolled away and came back.
import { SvelteMap } from 'svelte/reactivity';

const FOLDS = new SvelteMap<string, boolean>();
/** At most this many kept; the oldest go first. */
const MOST = 4000;

const at = (thread: string, entry: string, part: string) => `${thread}\u0000${entry}\u0000${part}`;

/** Her choice for a part of a reply (a step group, the summary's fold, "Show earlier steps"), or undefined. */
export function folded(thread: string, entry: string, part: string): boolean | undefined {
  return FOLDS.get(at(thread, entry, part));
}

export function setFold(thread: string, entry: string, part: string, open: boolean) {
  const k = at(thread, entry, part);
  FOLDS.delete(k);
  FOLDS.set(k, open);
  if (FOLDS.size > MOST) for (const old of FOLDS.keys()) {
    FOLDS.delete(old);
    if (FOLDS.size <= MOST) break;
  }
}
