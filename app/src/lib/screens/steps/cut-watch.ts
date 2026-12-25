// Round 29 (lane phone, Sam's 141): whether a step's path or command is cut (Steps.svelte, round 26 item 13) is
// measured for every row on the page by one observer, after the page is laid out: all the rows are read, then all
// are written. Each row had an observer of its own and was also measured the moment it was drawn, between the next
// rows' drawing, so a reply with a hundred steps laid the page out a hundred times as it opened (122 ms of a long
// thread's open on a phone's speed).

type Watch = { measure: () => boolean; set: (cut: boolean) => void };
const watched = new Map<Element, Watch>();
let ro: ResizeObserver | null = null;

function seen(entries: ResizeObserverEntry[]) {
  const ws: Watch[] = [];
  for (const e of entries) {
    const w = watched.get(e.target);
    if (w) ws.push(w);
  }
  const cut = ws.map((w) => w.measure());
  ws.forEach((w, i) => w.set(cut[i]));
}

/** Watches `node`: `measure` says whether it is cut, `set` is told. Returns the way to stop. */
export function watchCut(node: Element, measure: () => boolean, set: (cut: boolean) => void): () => void {
  if (typeof ResizeObserver === 'undefined') {
    set(measure());
    return () => {};
  }
  ro ??= new ResizeObserver(seen);
  watched.set(node, { measure, set });
  ro.observe(node);
  return () => {
    watched.delete(node);
    ro?.unobserve(node);
  };
}
