// THEMES.md, "The live check": after a theme is put on the page, the keys on screen are looked at again. A key that
// showed before and is hidden now, one whose words fit before and are cut now, or one whose words read at 4.5:1 before
// and under it now, refuses the theme: the page goes back to the look before and the engine hears why (an agent hears
// it as its tool's answer). Comparing with the look before keeps what the app does on purpose (an ellipsis on a long
// name, a disabled key) out of it. At most 400 keys, once per change of look; nothing runs at rest.
import { contrast, over, parseColour, type Rgba } from './colour';

interface Key {
  name: string;
  w: number;
  h: number;
  shown: boolean;
  /** Its own words overflow it. */
  cut: boolean;
  /** How much of it its clipping boxes and the window's width leave to be seen, 0 to 1. */
  frac: number;
  /** Something else is drawn over its middle. */
  covered: boolean;
  /** Its words' contrast, when it has words of its own. */
  ratio: number | null;
  /** How many of the boxes that hold it, itself included, the pointer is over (round 23 settings, lane fix2): a key
   *  shown on hover (a message's "Edit and send again") comes and goes with the pointer, not with the theme. The pane
   *  around it is hovered too, so a count, not a yes: the pointer leaving the message but not the pane changes it. */
  hover?: number;
}
export type Keys = Map<Element, Key>;

const KEYS = 'button, [role=button], [role=tab], [role=radio], [role=menuitem], a[href]';
const MOST = 400;

// Chromium serializes color-mix results as color(srgb ... / alpha).
// Only computed CSS reaches this path. Theme-file validation stays unchanged.
export function computedColour(value: string): Rgba | null {
  if (!value.startsWith('color(srgb ')) return parseColour(value);
  const parts = value.slice(11, -1).trim().split(/[\s/]+/).map(Number);
  if ((parts.length !== 3 && parts.length !== 4) || !parts.every(Number.isFinite)) return null;
  const [r,g,b,a=1] = parts;
  return [r*255,g*255,b*255,a];
}

function bgOf(el: Element, backdrop: Rgba): Rgba {
  const layers: Rgba[] = [];
  for (let e: Element | null = el; e; e = e.parentElement) {
    const c = computedColour(getComputedStyle(e).backgroundColor) ?? [0, 0, 0, 0];
    if (c[3] > 0) {
      layers.push(c);
      if (c[3] >= 1) break;
    }
  }
  let acc = backdrop;
  for (let i = layers.length - 1; i >= 0; i--) acc = over(layers[i], acc);
  return acc;
}

function opacity(el: Element): number {
  let o = 1;
  for (let e: Element | null = el; e && o > 0.01; e = e.parentElement) o *= Number(getComputedStyle(e).opacity);
  return o;
}

/** A box around a key, innermost first, as `visibleShare` reads it. */
export interface Around {
  overflowX: string;
  overflowY: string;
  rect: { left: number; top: number; right: number; bottom: number };
}

const scrolls = (o: string) => o === 'auto' || o === 'scroll';
const clips = (o: string) => o === 'hidden' || o === 'clip';

/** The share of a key its clipping boxes leave: a box that hides what overflows it (hidden, clip) on that axis, and the
 *  window's width. A box that scrolls on an axis does not cut on it: what is past its edge is reached by scrolling, and
 *  so is what the boxes around that one clip on that axis (round 23 settings, lane fix2: a key a roomier theme moved
 *  below Settings' scrolling pane was called cut by the dialog that clips the pane, and the theme refused). */
export function visibleShare(r: { left: number; top: number; right: number; bottom: number }, around: Around[], width: number): number {
  let L = r.left, T = r.top, R = r.right, B = r.bottom;
  let sx = false, sy = false;
  for (const a of around) {
    const cx = !sx && clips(a.overflowX);
    const cy = !sy && clips(a.overflowY);
    if (cx) { L = Math.max(L, a.rect.left); R = Math.min(R, a.rect.right); }
    if (cy) { T = Math.max(T, a.rect.top); B = Math.min(B, a.rect.bottom); }
    if (scrolls(a.overflowX)) sx = true;
    if (scrolls(a.overflowY)) sy = true;
  }
  if (!sx) {
    L = Math.max(L, 0);
    R = Math.min(R, width);
  }
  const area = (r.right - r.left) * (r.bottom - r.top);
  return area > 0 ? (Math.max(0, R - L) * Math.max(0, B - T)) / area : 0;
}

function seen(el: Element, r: DOMRect): number {
  const around: Around[] = [];
  for (let e = el.parentElement; e && e !== document.body; e = e.parentElement) {
    const cs = getComputedStyle(e);
    if (cs.overflowX === 'visible' && cs.overflowY === 'visible') continue;
    around.push({ overflowX: cs.overflowX, overflowY: cs.overflowY, rect: e.getBoundingClientRect() });
  }
  return visibleShare(r, around, innerWidth);
}

/** Round 18: the part of a key its boxes let be seen, scrolling boxes included (what is past a scrolling box's edge is
 *  reached by scrolling, so it is neither covered nor cut); null when none of it is. */
function inView(el: Element, r: DOMRect): { x: number; y: number } | null {
  let L = Math.max(r.left, 0), T = Math.max(r.top, 0), R = Math.min(r.right, innerWidth), B = Math.min(r.bottom, innerHeight);
  // The review button extends its touch target into the next line. When the
  // label scrolls away, that transparent margin alone isn't a visible key.
  if (el.classList.contains('review-changes') && el.children.length) {
    const labels = Array.from(el.children, child => child.getBoundingClientRect());
    T = Math.max(T, Math.min(...labels.map(b => b.top)));
    B = Math.min(B, Math.max(...labels.map(b => b.bottom)));
  }
  for (let e = el.parentElement; e && e !== document.body; e = e.parentElement) {
    // On a phone the transcript scrolls behind its floating composer. Test
    // the portion above it, including partially visible buttons at the foot.
    if ((e.classList.contains('pconv') && e.nextElementSibling?.classList.contains('pcomp')) ||
        (e.classList.contains('bconv') && e.nextElementSibling?.classList.contains('bcwrap'))) {
      const composer = e.nextElementSibling.getBoundingClientRect();
      if (composer.height > 0 && composer.left < R && composer.right > L) B = Math.min(B, composer.top);
    }
    const cs = getComputedStyle(e);
    if (cs.overflowX === 'visible' && cs.overflowY === 'visible') continue;
    const p = e.getBoundingClientRect();
    if (cs.overflowX !== 'visible') { L = Math.max(L, p.left); R = Math.min(R, p.right); }
    if (cs.overflowY !== 'visible') { T = Math.max(T, p.top); B = Math.min(B, p.bottom); }
  }
  return R - L >= 2 && B - T >= 2 ? { x: (L + R) / 2, y: (T + B) / 2 } : null;
}

/** Something else is drawn over the middle of what can be seen of a key. A key scrolled out of its box is not covered
 *  (round 18: one under a dialog's edge read as covered by the dim ground behind the dialog, and whether it did hung on
 *  the floating reset key a refused theme had left, so one refusal refused the next theme too). */
function coveredAt(el: Element, r: DOMRect): boolean {
  const v = inView(el, r);
  if (!v) return false;
  const x = Math.min(innerWidth - 1, Math.max(0, v.x));
  const y = Math.min(innerHeight - 1, Math.max(0, v.y));
  // What floats over everything for a while (a toast, a tip, the reset key a refusal leaves, an open menu) is looked
  // through: under it the key is judged by what the page itself draws there, so a float's place never decides a theme.
  // A key in the float itself is judged by the float, and what only holds a float there (the model menu's own place,
  // which grows with it) is the float's too.
  return drawnOver(document.elementsFromPoint(x, y), el);
}

/** Whether something other than the key, a float or what holds a float is on top at a point, from what is drawn there
 *  (topmost first). */
export function drawnOver(stack: Element[], el: Element): boolean {
  const floats = stack.map((e) => e.closest(PASSING)).filter((f): f is Element => !!f && !f.contains(el));
  const top = stack.find((e) => !floats.some((f) => f.contains(e) || (e.contains(f) && !e.contains(el))));
  return !!top && top !== el && !el.contains(top) && !top.contains(el);
}

/** Its own words run past the box that clips them (round 17). Words only: a drawn strip or picture past the edge (a
 *  pseudo-element, as Phosphor's oil strip) is not words, and a box that ends its words with an ellipsis on purpose
 *  (a long name) does not cut them: the app does that for any font. */
function wordsCut(el: Element): boolean {
  const w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  for (let n = w.nextNode(), i = 0; n && i < 24; n = w.nextNode(), i++) {
    // Icon-only controls keep their accessible names in intentionally clipped spans.
    if (!n.textContent?.trim() || n.parentElement?.closest('.sr')) continue;
    let box: Element | null = null;
    for (let e = n.parentElement; e; e = e === el ? null : e.parentElement) {
      const cs = getComputedStyle(e);
      if (cs.overflowX !== 'visible') {
        box = cs.textOverflow === 'ellipsis' ? null : e;
        break;
      }
    }
    if (!box) continue;
    range.selectNodeContents(n);
    const t = range.getBoundingClientRect();
    const b = box.getBoundingClientRect();
    if (t.width > 0 && (t.right > b.right + 2 || t.left < b.left - 2)) return true;
  }
  return false;
}

/** Floating things that come and go of their own (a toast, a tip, the reset key) or with the person (an open menu or
 *  pop-up: round 23 settings, lane fix2, four themes with wider type were refused because the open model menu grew
 *  over the "Deny" key beside it, which no one can press while the menu is open): what they lie over is not hidden by
 *  a theme. The keys in them are still looked at. */
export const PASSING =
  '.toast, .tip, .lumen-reset-float, [role=status], [role=alert], [role=tooltip], [role=menu], [role=listbox], .pop, .helper-list, .helper-scrim, .conv .nbw, .pscrim, .sheet[aria-modal=true]';

const nameOf = (el: Element) => (el.getAttribute('aria-label') || el.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 40) || el.tagName.toLowerCase();

/** How many of a key's boxes, itself included, are under the pointer. */
function hovered(el: Element): number {
  let n = 0;
  try {
    for (let e: Element | null = el; e; e = e.parentElement) if (e.matches(':hover')) n++;
  } catch {
    return 0;
  }
  return n;
}

/** The keys on screen now, as the live check compares them. */
export function keysNow(): Keys {
  const out: Keys = new Map();
  if (typeof document === 'undefined') return out;
  const vw = innerWidth, vh = innerHeight;
  // A native window has no opaque DOM ancestor. Use the theme's flat ground
  // as the fallback behind its translucent layers, including in dark mode.
  const root = document.documentElement;
  const ground = root.dataset.material === 'on' && computedColour(getComputedStyle(root).getPropertyValue('--color-ground-detail').trim());
  const backdrop: Rgba = ground || [255,255,255,1];
  for (const el of document.querySelectorAll(KEYS)) {
    if (out.size >= MOST) break;
    if (el.closest('[aria-hidden=true], .sr, [inert]')) continue;
    const r = el.getBoundingClientRect();
    if (r.bottom < 0 || r.right < 0 || r.top > vh || r.left > vw) continue;
    const cs = getComputedStyle(el);
    const disabled = el.matches('[disabled], [aria-disabled=true]');
    const shown = r.width >= 2 && r.height >= 2 && cs.visibility !== 'hidden' && opacity(el) > 0.5;
    const cut = wordsCut(el);
    let ratio: number | null = null;
    const text = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent?.trim()) || !!el.querySelector(':scope > span, :scope > b');
    if (shown && !disabled && text) {
      const fg = computedColour(cs.color);
      if (fg) {
        const bg = bgOf(el, backdrop);
        ratio = contrast(fg[3] < 1 ? over(fg, bg) : fg, bg);
      }
    }
    out.set(el, { name: nameOf(el), w: Math.round(r.width), h: Math.round(r.height), shown, cut, frac: shown ? seen(el, r) : 0, covered: shown && coveredAt(el, r), ratio, hover: hovered(el) });
  }
  return out;
}

/** What is wrong after a change of look, comparing with the keys before; empty when nothing is. */
export function liveProblems(before: Keys, after: Keys = keysNow()): string[] {
  const out: string[] = [];
  for (const [el, b] of before) {
    if (out.length >= 5) break;
    if (!el.isConnected) continue;
    const a = after.get(el);
    // The pointer came onto it or left it between the two looks: what hover shows or hides is the pointer's, not the
    // theme's (a theme the same as Next was refused for "Edit and send again" going with the pointer).
    if (a && (a.hover ?? 0) !== (b.hover ?? 0)) continue;
    // Moved out of the window (the page grew roomier) is not hidden: it is still drawn where a scroll reaches it.
    if (!a) {
      const r = el.getBoundingClientRect();
      if (r.width >= 2 && r.height >= 2 && getComputedStyle(el).visibility !== 'hidden') continue;
    }
    // Folded into a menu on purpose (the thread bar's tool keys go into More when the bar is too narrow, `data-folded`):
    // still reached, through the menu. A wider face (pixel letters) folds them where Next's didn't; that is no fault.
    if (b.shown && a && !a.shown && el.closest('[data-folded]')) continue;
    if (b.shown && (!a || !a.shown)) out.push(`The key “${b.name}” is hidden: it was ${b.w} by ${b.h} px and is ${a ? `${a.w} by ${a.h}, ${a.shown ? 'shown' : 'not drawn'}` : 'off the screen'} now.`);
    else if (a && b.shown && !b.covered && a.covered) out.push(`The key “${b.name}” is hidden: something else is drawn over it now.`);
    else if (a && b.frac >= 0.98 && a.frac < 0.95) out.push(`The key “${b.name}” is cut: ${Math.round((1 - a.frac) * 100)}% of it is outside the box it sits in now.`);
    else if (a && !b.cut && a.cut) out.push(`The key “${b.name}” is cut: its words no longer fit its ${a.w} px.`);
    else if (a && b.ratio !== null && a.ratio !== null && b.ratio >= 4.5 && a.ratio < 4.5) out.push(`The key “${b.name}” reads at ${a.ratio.toFixed(2)}:1; text needs 4.5:1.`);
  }
  return out;
}
