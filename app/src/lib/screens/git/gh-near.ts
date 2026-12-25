// Round 18 (github): a GitHub page's pictures and link chips are asked for only as they come near the screen (a pull
// request with 300 comments asked for every avatar, picture and chip at once: hundreds of engine calls, each a `gh` or
// a fetch on the computer, landing together). One observer for them all; each element is told once.
const told = new WeakMap<Element, () => void>();
let io: IntersectionObserver | null = null;

/** Calls `then` once, when `el` is within about a screen of being seen; returns a way to stop waiting. */
export function whenNear(el: Element, then: () => void): () => void {
  if (typeof IntersectionObserver === 'undefined') {
    then();
    return () => {};
  }
  io ??= new IntersectionObserver(
    (seen) => {
      for (const e of seen) {
        if (!e.isIntersecting) continue;
        const f = told.get(e.target);
        told.delete(e.target);
        io!.unobserve(e.target);
        f?.();
      }
    },
    { rootMargin: '900px 0px' },
  );
  told.set(el, then);
  io.observe(el);
  return () => {
    told.delete(el);
    io?.unobserve(el);
  };
}
