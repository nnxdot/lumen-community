// Round 28 (item 108, way B: tabs in the bar). Each column of Side by Side is an App of its own (columns.ts); its tab
// lives in the window's bar, outside the column, and its menu acts on that column's App. The columns put themselves
// here while they show, so a tab finds its column's App, and a menu or dialog drawn from the bar acts there.
import { getContext, setContext } from 'svelte';
import type { App } from '../../state/app.svelte';

// A column of Side by Side on a computer (SplitCell), not any column-like screen: a thread in a window of its own
// (OneWindow) and the Fold's pages mark themselves `markColumn` too, and keep their head.
const SIDE_COL = Symbol('side-col');
export const markSideCol = () => setContext(SIDE_COL, true);
export const inSideCol = () => getContext<boolean | undefined>(SIDE_COL) === true;

/** The column's App for each thread in Side by Side, while its column shows; `menu`: the thread whose tab's menu is
 *  open (its column is ringed, so it is plain which column the menu acts on). */
export const cols = $state({ apps: {} as Record<string, App>, menu: null as string | null });

/** A dialog a tab's menu asked for (Rename, Delete), drawn by the bar in the column's App. */
export const tabAsk = $state({ rename: null as string | null, del: null as string | null });

/** Moves a thread `by` places along (−1 to the left, 1 to the right), within the list. */
export function moved(ids: string[], id: string, by: number): string[] {
  const i = ids.indexOf(id);
  const j = Math.max(0, Math.min(ids.length - 1, i + by));
  if (i < 0 || i === j) return ids;
  const out = ids.slice();
  out.splice(i, 1);
  out.splice(j, 0, id);
  return out;
}

/** Puts `id` at `to` (its index once it is out of the list). */
export function placed(ids: string[], id: string, to: number): string[] {
  const out = ids.filter((x) => x !== id);
  if (out.length === ids.length) return ids;
  out.splice(Math.max(0, Math.min(out.length, to)), 0, id);
  return out.every((x, i) => x === ids[i]) ? ids : out;
}
