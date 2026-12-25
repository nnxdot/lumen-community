// What a picture's "read once it is near the screen" measures against (lane fix2): the nearest ancestor that scrolls
// (the conversation). With the window as the observer's root, the reach past the edge (its rootMargin) ends at the
// scroller's clip, so a picture just below the conversation's visible part was never read until scrolled to.
export function scrollerOf(node: HTMLElement): HTMLElement | null {
  for (let e = node.parentElement; e; e = e.parentElement) if (/auto|scroll/.test(getComputedStyle(e).overflowY)) return e;
  return null;
}
