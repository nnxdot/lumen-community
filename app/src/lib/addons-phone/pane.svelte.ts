// Round 19 (addons-phone): an add-on's pane on a phone (a page of its own over what is there) and on the Fold (the
// right page), ADDONS.md §3.1 `pane`. Joined at merge to lane addons-screens' one record of the open page
// (`addons/screens/page.svelte.ts` `adp.page`), which the app's Back closes and its depth counts: so the system's Back
// and gesture close it, as do the page's own back key and a swipe to the right on its head.
import { adp } from '../addons/screens/page.svelte';

export interface PaneAt {
  addonId: string;
  partId: string;
  /** A thread-scoped pane: the thread it was opened from. */
  threadId?: string | null;
}

export const pane = {
  get at(): PaneAt | null {
    return adp.page;
  },
};

export function openAddonPane(at: PaneAt) {
  adp.page = { addonId: at.addonId, partId: at.partId, threadId: at.threadId ?? null };
}

export function closeAddonPane() {
  adp.page = null;
}
