// r12-settings (UI-RULES.md, "Dialogs and pages"): inside Settings on a computer a flow opens as a page that takes the
// right side (Back and its title; the sections stay at the left), never as a dialog over Settings. Settings' pop-up
// gives its parts this: where a page goes, the pages open now (the last is on top; Esc and Back close it first), and
// how to close Settings itself. A phone's and a Fold's Settings give none, and their flows stay as they were.
import { getContext, setContext } from 'svelte';

export type SetPages = {
  /** The layer over Settings' right side that a page is drawn in. */
  host: HTMLElement | null;
  /** Each open page's close, oldest first. */
  open: { id: number; close: () => void }[];
  /** Closes Settings. */
  closeAll: () => void;
};

const KEY = Symbol('set-pages');
let next = 1;

export function provideSetPages(p: SetPages) {
  setContext(KEY, p);
}

/** Settings' pages when this part is drawn in Settings' pop-up on a computer, else nothing. */
export function setPagesHere(): SetPages | undefined {
  return getContext<SetPages | undefined>(KEY);
}

export function pageId() {
  return next++;
}
