// Tooltips for the whole app from one listener: any element with data-tip="Label" or "Label|Key".
// 500 ms before the first; instant if one was showing in the last 400 ms; a 125 ms fade; none after a press
// until the pointer leaves what was pressed; a mouse only (UI-RULES.md section 7).
import { capWord, osOfPage } from './keycap';

let el: HTMLDivElement | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;
let shownAt = 0;
let target: Element | null = null;
let mute: DOMRect | null = null;

function hide() {
  clearTimeout(timer);
  timer = undefined;
  if (el) {
    el.remove();
    el = null;
    shownAt = performance.now();
  }
  target = null;
}

/** Sam, 2026-12-04: "cut it down on the tooltips, almost everything has a tooltip". A tip shows only where it adds
 *  something the screen doesn't say: on a control whose face has no words (an icon, a count), on words cut short (its
 *  whole text), and on a control that can't be used now (why). Words already on screen get no tip, whatever its
 *  data-tip says. One rule here, so every screen, old and new, follows it. */
export function worthTip(t: Element): boolean {
  const he = t as HTMLElement;
  if (he.getAttribute('aria-disabled') === 'true' || (he as HTMLButtonElement).disabled) return true;
  if (cutShort(he)) return true;
  const seen = (he.innerText ?? he.textContent ?? '').trim();
  return !/\p{L}{2,}/u.test(seen);
}

/** Whether `t`, or a line of words inside it, is cut short (an ellipsis or a clipped overflow). */
function cutShort(t: HTMLElement): boolean {
  const over = (e: Element) => e.clientWidth > 0 && e.scrollWidth > e.clientWidth + 1;
  if (over(t)) return true;
  for (const e of t.querySelectorAll('*')) if (over(e)) return true;
  return false;
}

function show(t: Element) {
  const warm = performance.now() - shownAt < 400 || !!el;
  hide();
  target = t;
  timer = setTimeout(() => {
    timer = undefined;
    if (!t.isConnected || target !== t) return;
    const raw = t.getAttribute('data-tip') ?? '';
    if (!raw || !worthTip(t)) return;
    // "Label|key|key": the words, then each key the action has (Search has Ctrl K and Ctrl T).
    const [label, ...keys] = raw.split('|');
    const d = document.createElement('div');
    d.className = 'tip';
    d.setAttribute('role', 'tooltip');
    d.dataset.state = warm ? 'instant-open' : 'delayed-open';
    d.textContent = label;
    for (const key of keys) {
      const k = document.createElement('span');
      // Round 10: the one cap (styles/r10-thread.css), named for this computer (ui/keycap.ts).
      k.className = 'kc';
      k.textContent = capWord(osOfPage(), key);
      d.append(' ', k);
    }
    d.style.position = 'fixed';
    d.style.left = '0px';
    d.style.top = '0px';
    // r16-devin (Sam's picture: a tip cut mid-word, over the pickers beside it): a tip wraps to its whole text within
    // the window, never cut, whatever a stylesheet says.
    d.style.whiteSpace = 'normal';
    // Sam: tips broke onto new lines for no reason ("Maximiz / e"). The app's border-box made `max-content` the
    // border box, so the padding came out of the words' room; and `anywhere` let a word break mid-way to fit.
    d.style.boxSizing = 'content-box';
    d.style.overflowWrap = 'break-word';
    d.style.overflow = 'visible';
    d.style.textOverflow = 'clip';
    d.style.width = 'max-content';
    d.style.maxWidth = `${Math.max(120, Math.min(320, innerWidth - 32))}px`;
    document.body.append(d);
    const [x, y, below] = place(t, d);
    d.style.left = `${Math.round(x)}px`;
    d.style.top = `${Math.round(y)}px`;
    d.style.transformOrigin = below ? 'top center' : 'bottom center';
    el = d;
  }, warm ? 0 : 500);
}

/** What a tip must not cover: anything that can be pressed or typed in. */
const CONTROL = 'button, a[href], input, select, textarea, summary, [role="button"], [role="menuitem"], [role="radio"], [role="checkbox"], [role="switch"], [role="tab"], [role="combobox"], [role="slider"], [tabindex]:not([tabindex="-1"])';

/** The part of `t` its words take: a line as wide as its row is pointed at by its words, not its middle. */
function wordsOf(t: Element, r: DOMRect): { left: number; right: number } {
  try {
    const range = document.createRange();
    range.selectNodeContents(t);
    const w = range.getBoundingClientRect();
    if (w.width > 0 && w.width < r.width) return { left: Math.max(r.left, w.left), right: Math.min(r.right, w.right) };
  } catch {
    /* no range: the whole of it */
  }
  return { left: r.left, right: r.right };
}

/** The controls a tip could cover: each one's box, where it is on top (not under a dialog), other than `t` and what
 *  holds it or it holds. Read once a tip, while it is placed. */
function controlsNear(t: Element): DOMRect[] {
  const out: DOMRect[] = [];
  for (const c of document.querySelectorAll(CONTROL)) {
    if (c === t || c.contains(t) || t.contains(c)) continue;
    // Round 18 (github): one off the screen in a block not drawn (content-visibility) is skipped, not laid out to be measured.
    if (c.checkVisibility?.({ contentVisibilityAuto: true } as CheckVisibilityOptions) === false) continue;
    const b = c.getBoundingClientRect();
    if (b.width < 1 || b.height < 1 || b.bottom < 0 || b.top > innerHeight || b.right < 0 || b.left > innerWidth) continue;
    const top = document.elementFromPoint(Math.min(innerWidth - 1, Math.max(0, b.left + b.width / 2)), Math.min(innerHeight - 1, Math.max(0, b.top + b.height / 2)));
    if (top && (top === c || c.contains(top))) out.push(b);
  }
  return out;
}

/** How many of them a tip at x, y of w by h covers. */
function covers(near: DOMRect[], x: number, y: number, w: number, h: number): number {
  return near.filter((b) => x < b.right && b.left < x + w && y < b.bottom && b.top < y + h).length;
}

/** Below the line it belongs to, else above, else beside its words; the first place that covers no other control
 *  (where none is free, the one that covers fewest), always inside the window and never over what it belongs to. */
function place(t: Element, d: HTMLElement): [number, number, boolean] {
  const near = controlsNear(t);
  const wide = d.offsetWidth;
  let best: [number, number, boolean, number] | null = null,
    bestMax = wide;
  // Where no place is free at its width, the same words narrower, on more lines.
  for (const max of [wide, 240, 180].filter((m, i) => i === 0 || m < wide)) {
    d.style.maxWidth = `${max}px`;
    const got = placeAt(t, near, d.offsetWidth, d.offsetHeight);
    if (!best || got[3] < best[3]) [best, bestMax] = [got, max];
    if (got[3] === 0) break;
  }
  d.style.maxWidth = `${bestMax}px`;
  return [best![0], best![1], best![2]];
}

function placeAt(t: Element, near: DOMRect[], w: number, h: number): [number, number, boolean, number] {
  const r = t.getBoundingClientRect();
  const words = wordsOf(t, r);
  const inX = (x: number) => Math.max(6, Math.min(innerWidth - w - 6, x));
  // Centred on its words, then at their start or end, then at its row's edges: the first that is free.
  const xs = [...new Set([inX((words.left + words.right) / 2 - w / 2), inX(words.left), inX(words.right - w), inX(r.left), inX(r.right - w)])];
  // Above or below the line it is on: the controls beside it on that line (a picker taller than its words) too.
  let top = r.top,
    bottom = r.bottom;
  for (const b of near)
    if (b.top < r.bottom && r.top < b.bottom) {
      top = Math.min(top, b.top);
      bottom = Math.max(bottom, b.bottom);
    }
  const down = bottom + 6,
    up = top - h - 6;
  const tries: [number, number, boolean][] = [];
  if (down + h <= innerHeight - 4) xs.forEach((x) => tries.push([x, down, true]));
  if (up >= 4) xs.forEach((x) => tries.push([x, up, false]));
  // Beside it, for a small one in a crowded line (never over a line as wide as its row).
  const midY = Math.max(4, Math.min(innerHeight - h - 4, r.top + r.height / 2 - h / 2));
  if (r.right + 8 + w <= innerWidth - 6) tries.push([r.right + 8, midY, true]);
  if (r.left - 8 - w >= 6) tries.push([r.left - 8 - w, midY, true]);
  if (!tries.length) return [xs[0], Math.max(4, Math.min(innerHeight - h - 4, down)), true, 1];
  let best = tries[0],
    least = Infinity;
  for (const c of tries) {
    const n = covers(near, c[0], c[1], w, h);
    if (n === 0) return [...c, 0];
    if (n < least) [best, least] = [c, n];
  }
  return [...best, least];
}

const inMute = (e: PointerEvent) => !!mute && e.clientX >= mute.left && e.clientX <= mute.right && e.clientY >= mute.top && e.clientY <= mute.bottom;

/** `first`: the hover that loaded this module, answered at once. */
export function installTips(first?: PointerEvent) {
  const over = (e: PointerEvent) => {
    if (e.pointerType !== 'mouse' || inMute(e)) return;
    const t = (e.target as Element).closest?.('[data-tip]') ?? null;
    if (t && t !== target) show(t);
    else if (!t && target) hide();
  };
  const move = (e: PointerEvent) => {
    if (mute && !inMute(e)) mute = null;
  };
  const down = (e: PointerEvent) => {
    const t = (e.target as Element).closest?.('[data-tip]');
    mute = t ? t.getBoundingClientRect() : null;
    hide();
  };
  // Opening a context menu may have no pointerdown (keyboard or native menu key).
  // Ignore synthetic hover as the menu takes focus and again when it closes.
  const context = (e: MouseEvent) => {
    const trigger = (e.target as Element).closest?.('[data-send-options]');
    if (!trigger) return;
    mute = trigger.getBoundingClientRect();
    hide();
  };
  const key = () => hide();
  document.addEventListener('pointerover', over);
  document.addEventListener('pointermove', move, true);
  document.addEventListener('pointerdown', down, true);
  document.addEventListener('contextmenu', context, true);
  document.addEventListener('keydown', key, true);
  window.addEventListener('blur', hide);
  if (first) over(first);
  return () => {
    hide();
    document.removeEventListener('pointerover', over);
    document.removeEventListener('pointermove', move, true);
    document.removeEventListener('pointerdown', down, true);
    document.removeEventListener('contextmenu', context, true);
    document.removeEventListener('keydown', key, true);
    window.removeEventListener('blur', hide);
  };
}
