// A picture's right-click and long-press menu (THREAD-13), for Lumen's own menu (context/items.ts): a picture on the
// page carries `data-pic` with a key, and what it offers is asked of the picture itself here. Small and with no
// imports, so the menu's module takes nothing else with it.
export type PicAct = { label: string; icon?: string; run: () => unknown };
type Offer = () => { title: string; items: PicAct[] } | null;

const offers = new Map<string, Offer>();
let n = 0;
/** Registers a picture's menu; returns its key and the way to take it back. */
export function offer(f: Offer): [string, () => void] {
  const key = 'p' + ++n;
  offers.set(key, f);
  return [key, () => offers.delete(key)];
}
/** What the picture under `t` offers, if it is one of these. */
export function picMenu(t: Element): { title: string; items: PicAct[] } | null {
  const k = t.closest<HTMLElement>('[data-pic]')?.dataset.pic;
  return (k && offers.get(k)?.()) || null;
}
