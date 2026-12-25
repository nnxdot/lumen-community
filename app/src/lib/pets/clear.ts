// Round 24, lane pets: whether the place a pet would sit is clear. The pet never covers anything (Sam, round 24): not
// the toolbar on the box's edge, not a strip or a key above the box (the work line, queued messages, the request's
// edge, the fresh-start strip, the next pill), not the thread's last words. It looks at what is under its box (it
// takes no pointer, so hit testing passes through it) and hides where anything there is more than the ground.
export interface Box {
  left: number;
  top: number;
  width: number;
  height: number;
}

const PRESSABLE = 'button, a, input, textarea, select, label, [role="button"], [role="link"], [role="toolbar"], [role="menu"], [role="dialog"], [tabindex]:not([tabindex="-1"])';

/** Points across the box, kept a few pixels inside it. */
export function samples(b: Box): [number, number][] {
  const xs = [b.left + 3, b.left + b.width / 2, b.left + b.width - 3];
  const ys = [b.top + 3, b.top + b.height / 2, b.top + b.height - 3];
  return xs.flatMap((x) => ys.map((y) => [x, y] as [number, number]));
}

const meets = (a: DOMRect | Box, b: Box) => a.left < b.left + b.width && a.left + a.width > b.left && a.top < b.top + b.height && a.top + a.height > b.top;

/** Whether `el`, met at a point in the box, is something the pet would cover. Ground is what holds the box (its
 *  panes) and a large plain surface with nothing drawn where the pet is. */
export function covers(el: Element, b: Box, comp: Element, at?: readonly [number, number]): boolean {
  if (el.contains(comp)) return false;
  // Round 25 (lane feel): met outside its own box, an element was reached through an invisible touch target (a phone's
  // chips reach past their edges for a finger, Phosphor's access chip under the phone's pet): nothing is drawn there.
  if (at) {
    const r = el.getBoundingClientRect();
    if (at[0] < r.left - 0.5 || at[0] > r.right + 0.5 || at[1] < r.top - 0.5 || at[1] > r.bottom + 0.5) return false;
  }
  const big = (e: Element) => {
    const r = e.getBoundingClientRect();
    return r.width >= b.width * 3 && r.height >= b.height * 3;
  };
  // A key, a link, a field: covered. A large row that takes the keyboard (a reply in the thread) is ground where it is
  // empty; its words and its own keys are judged below and by the points that meet them.
  const press = el.closest(PRESSABLE);
  if (press && !big(press)) return true;
  if (/^(img|svg|canvas|video|picture|iframe)$/i.test(el.tagName) || el.closest('svg')) return true;
  // Words under the box.
  for (const n of el.childNodes) {
    if (n.nodeType !== 3 || !n.textContent?.trim()) continue;
    const r = document.createRange();
    r.selectNodeContents(n);
    if ([...r.getClientRects()].some((x) => meets(x, b))) return true;
  }
  // A card, chip or strip: something painted that is not a large surface.
  if (big(el)) return false;
  const cs = getComputedStyle(el);
  const painted = !/^(transparent|rgba\(0, 0, 0, 0\))$/.test(cs.backgroundColor) || parseFloat(cs.borderTopWidth) > 0 || parseFloat(cs.borderBottomWidth) > 0;
  return painted;
}

/** Whether anything is where the pet would sit. Round 26 (lane composer, C1): `gap` keeps that much room clear above
 *  and beside the box too, since the points are taken a few pixels inside it and a key just touching its edge (a
 *  question's Skip over a phone's box) was missed. */
export function blocked(box: Box, comp: Element, gap = 0): boolean {
  if (typeof document === 'undefined' || typeof document.elementsFromPoint !== 'function') return false;
  const b = gap ? { left: box.left - gap, top: box.top - gap, width: box.width + gap * 2, height: box.height + gap } : box;
  if (b.top < 0 || b.left < 0 || b.left + b.width > innerWidth) return true;
  for (const [x, y] of samples(b)) {
    // Round 26 (Sam's 49): the pet's own body takes a click now, so it is looked through, never judged as what it covers.
    const top = document.elementsFromPoint(x, y).find((e) => !e.closest('.cpet'));
    if (!top) continue;
    // Each point is judged where it met its element (a touch target reaches past its box), so none is skipped.
    if (covers(top, b, comp, [x, y])) return true;
  }
  return false;
}

// Round 25 (lane feel, Sam's choice A): on a phone and the Fold the pet stands just above the message box, at its right,
// over the send key (or Stop): outside the box, so it never meets the box's own toolbar (which sits on the box's top
// edge from the left) and changes nothing in it. Smaller than the computer's: 2 px a pixel of its 12 x 10 grid.
export const ABOVE_W = 24;
export const ABOVE_H = 20;
/** Where the phone's pet stands: centred over the box's last key (send or Stop), kept inside the box's width, its feet
 *  on whatever is highest there: the box's top edge, or the box's toolbar where it reaches that far (Phosphor's is one
 *  band across the whole box, straddling its edge). `key` null: at the box's right end. */
export function aboveSpot(
  box: { left: number; top: number; right: number },
  key: { left: number; width: number } | null,
  bars: readonly { left: number; right: number; top: number }[] = [],
): Box {
  const mid = key ? key.left + key.width / 2 : box.right - 26;
  const left = Math.round(Math.min(box.right - ABOVE_W - 6, Math.max(box.left + 6, mid - ABOVE_W / 2)));
  let floor = box.top;
  for (const b of bars) if (b.left < left + ABOVE_W && b.right > left && b.top < floor) floor = b.top;
  return { left, top: Math.round(floor - ABOVE_H), width: ABOVE_W, height: ABOVE_H };
}

/** Round 26 (lane composer, C1): where the mood's mark will be once the pet stands at `at`: the mark as it is drawn
 *  now (`mark`), moved with the pet (`pet`, where the pet is drawn now). An empty mark is no box. */
export function markBox(pet: Box, mark: Box, at: Box): Box {
  if (mark.width <= 0 || mark.height <= 0) return { left: at.left, top: at.top, width: 0, height: 0 };
  return { left: at.left + (mark.left - pet.left), top: at.top + (mark.top - pet.top), width: mark.width, height: mark.height };
}

/** Round 26 (lane composer, Sam's 49): a key under the point where the pet was clicked (a key that came while the pet
 *  stood there, before it looked again), or null: the click is that key's, never the pet's (C1). A large row that
 *  takes the keyboard is ground, as `covers` judges it. */
export function keyAt(x: number, y: number, b: Box): HTMLElement | null {
  if (typeof document === 'undefined' || typeof document.elementsFromPoint !== 'function') return null;
  const el = document.elementsFromPoint(x, y).find((e) => !e.closest('.cpet'));
  const k = el?.closest<HTMLElement>(PRESSABLE);
  if (!k) return null;
  const r = k.getBoundingClientRect();
  return r.width >= b.width * 3 && r.height >= b.height * 3 ? null : k;
}
