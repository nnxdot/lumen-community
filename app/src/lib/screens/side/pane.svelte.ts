// What of side chats is in the first script (round 9, lane windows): which thread's side chat or second opinion shows,
// beside the thread on a computer and as a page over it on a phone and a Fold, so the system's Back closes the page;
// and on a Fold, Back leaves Side by Side's two pages.
import { split } from './split-ids.svelte';

export const sidePane = $state({ owner: null as string | null, side: null as string | null, gist: null as string | null });

/** Back on a phone or a Fold: the side chat's page closes first, then a Fold's Side by Side. */
export function closeSidePage(touch: boolean) {
  if (!touch) return false;
  if (sidePane.owner) {
    sidePane.owner = sidePane.side = null;
    return true;
  }
  if (!split.ids.length) return false;
  split.ids = [];
  return true;
}
/** How many steps Back takes through them. */
export const sideDepth = (touch: boolean) => (touch ? (sidePane.owner ? 1 : 0) + (split.ids.length ? 1 : 0) : 0);
