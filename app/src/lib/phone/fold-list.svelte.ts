// Round 26 (lane head, item 32; Sam: "Fullscreen thread is not a thing on fold/tablet"): the open Fold's and a
// tablet's thread list, hidden by the key in the thread's head so the thread fills the screen, as a computer's list
// key does. Kept on this device. While it is hidden it holds Android's Back (phone/back-stack.svelte.ts): Back brings
// the list back first, before it leaves the page. The seam and the fold's own rules (phone/posture.svelte.ts) hold
// whenever the list shows; while it is hidden there is no seam, the thread's page is the whole screen.
import { holdBack } from './back-stack.svelte';

const KEY = 'lumen-next.fold-list';

function kept(): boolean {
  try {
    return JSON.parse(localStorage.getItem(KEY) || 'null')?.hidden === true;
  } catch {
    return false;
  }
}

export const foldList = $state({ hidden: kept() });

let release: (() => void) | null = null;

/** Back brings the list back while it is hidden; called when the Fold's page shows and whenever the list changes. */
export function holdFoldBack(on: boolean) {
  if (on && !release) release = holdBack(() => setFoldList(false));
  else if (!on && release) {
    release();
    release = null;
  }
}

export function setFoldList(hidden: boolean) {
  foldList.hidden = hidden;
  try {
    localStorage.setItem(KEY, JSON.stringify({ hidden }));
  } catch {
    /* no storage: kept for this session only */
  }
}

export const toggleFoldList = () => setFoldList(!foldList.hidden);
