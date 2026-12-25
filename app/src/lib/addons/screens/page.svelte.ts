// Round 19, lane addons-screens: which add-on pane is open, kept small for the first script (the app's Back and its
// depth read it). On a computer a pane shows beside its thread (by the thread's id; a global pane under "*"); on a
// phone it is a page of its own over what is there, and on an open Fold the right page; Back closes it.
export interface PaneAt {
  addonId: string;
  partId: string;
  /** The thread it was opened from (a thread pane's own; a global pane follows the thread on screen). */
  threadId: string | null;
}
export const adp = $state({ pane: {} as Record<string, PaneAt>, page: null as PaneAt | null });

/** Back on a phone and a Fold: the add-on's page closes. */
export function closeAddonPage(): boolean {
  if (!adp.page) return false;
  adp.page = null;
  return true;
}
export const addonDepth = () => (adp.page ? 1 : 0);
