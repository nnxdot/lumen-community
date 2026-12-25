// REMOTE.md "Never an approval queued blind" (round 9): whether the whole request is on screen now. A request's card
// (the Inbox's detail and the phone's request page: its title and its card; a thread's inline card on a computer)
// counts only when it is entirely within the window and nothing in it is cut: no word scrolled out, folded or ended
// with an ellipsis.

/** The places a request is shown, each with the parts that must be whole. */
// Round 14 (r14-phone, Sam's 14): the thread's minimal request block (screens/thread/ReqBlock.svelte), a phone's and a
// Fold's request now as a computer's; an answered one's record (.r10rec) is not a request.
const CARDS = ['.pdet .card.t-amber', '.db .card.t-amber', '.askc.t-amber', '.r10ask:not(.r10rec)'];
const TITLES = ['.pdet .tt', '.db .tt'];

function inside(el: Element) {
  const r = el.getBoundingClientRect();
  if (r.width <= 0 || r.height <= 0) return false;
  if (!(r.top >= -0.5 && r.left >= -0.5 && r.bottom <= innerHeight + 0.5 && r.right <= innerWidth + 0.5)) return false;
  // Round 14 (r14-phone): within the window is not enough: a box that clips what it holds (the conversation's
  // scroller) can hide part of it while the window still has room, as a thread's request block shows on a short phone.
  for (let a = el.parentElement; a && a !== el.ownerDocument.body; a = a.parentElement) {
    const cs = getComputedStyle(a);
    if (cs.overflowX === 'visible' && cs.overflowY === 'visible') continue;
    const b = a.getBoundingClientRect();
    if (r.top < b.top - 0.5 || r.left < b.left - 0.5 || r.bottom > b.bottom + 0.5 || r.right > b.right + 0.5) return false;
  }
  return true;
}

/** Something in it is cut: a box that hides what overflows it, and has more than it shows. */
function cut(root: Element) {
  for (const el of [root, ...root.querySelectorAll('*')]) {
    if (!(el instanceof HTMLElement) || !el.offsetParent) continue;
    const cs = getComputedStyle(el);
    const hx = cs.overflowX !== 'visible';
    const hy = cs.overflowY !== 'visible';
    if ((hx && el.scrollWidth > el.clientWidth + 1) || (hy && el.scrollHeight > el.clientHeight + 1)) return true;
    if (cs.textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth + 1) return true;
  }
  return false;
}

export function wholeOnScreen(doc: Document | undefined = typeof document === 'undefined' ? undefined : document): boolean {
  if (!doc) return false;
  for (const sel of CARDS) {
    for (const card of doc.querySelectorAll(sel)) {
      if (!inside(card) || cut(card)) continue;
      // Its title, where the place has one, whole too.
      const page = card.closest('.pdet, .db');
      const title = page ? TITLES.map((t) => page.querySelector(t.split(' ')[1])).find(Boolean) : null;
      if (title && (!inside(title) || cut(title))) continue;
      return true;
    }
  }
  return false;
}
