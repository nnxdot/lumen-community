// Round 26 (lane pop, Sam's 23, drawing 9-popups): what the stylesheets can't do alone for a pop-up's motion
// (styles/inbox.css and r12-dialogs.css have the rules).
//
// Its origin: a dialog grows out of the key that opened it. Bits UI gives a menu's and a popover's origin (their
// trigger, as --bits-*-transform-origin); a dialog has none, so the key last pressed, a moment before the dialog came,
// gives it here: its centre, as the dialog's transform origin, kept within a little of the dialog's own box so a key
// far away does not throw it across the window. A dialog no key opened keeps the stylesheet's, just below its centre.
//
// Its way out: Bits UI keeps a closing pop-up drawn until its closing animation ends, but only while the component
// that holds it stays; most dialogs are taken away by their owner the moment they close (`{#if}` round them), which
// took them off in one frame. So when a pop-up Bits UI put on the page's body leaves it still open, a stand-in (a copy
// that takes no clicks, no keyboard and no reader) is drawn in its place for its way out, and goes when that ends.

/** The pop-ups a key opens that Bits UI gives no origin: dialogs and Settings' pop-up. */
const DIALOGS = '.dialog, .sdlg';
/** What Bits UI puts on the body that has a way out: dialogs, the command menu, Settings, a scrim, a menu's frame. */
const FLOATS = '.dialog, .sdlg, .menu, .scrim, .pop';
/** How long after a press a dialog still counts as that key's, in ms. */
const WITHIN = 400;
/** The longest a stand-in stays, whatever its animation says (ms). */
const LONGEST = 400;

let last: { x: number; y: number; t: number } | null = null;
let started = false;

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** The transform origin, in percent of the box `r`, that puts the scale's still point on (`x`, `y`), kept from 10%
 *  outside the box at the sides and the top to 15% below it. */
export function originFor(x: number, y: number, r: { left: number; top: number; width: number; height: number }): string {
  const ox = clamp((x - r.left) / r.width, -0.1, 1.1) * 100;
  const oy = clamp((y - r.top) / r.height, -0.1, 1.15) * 100;
  return `${+ox.toFixed(1)}% ${+oy.toFixed(1)}%`;
}

function aim(el: HTMLElement) {
  const k = last;
  last = null;
  if (!k || performance.now() - k.t > WITHIN) return;
  // Measured without its entrance (which starts again, unseen, before the first frame).
  const was = el.style.animation;
  el.style.animation = 'none';
  const r = el.getBoundingClientRect();
  el.style.animation = was;
  if (r.width && r.height) el.style.transformOrigin = originFor(k.x, k.y, r);
}

/** The pop-up in a node that left the body while still open (itself, or the menu inside Bits UI's floating frame). */
export function leftOpen(n: Node): HTMLElement | null {
  if (!(n instanceof HTMLElement) || 'ghost' in n.dataset) return null;
  const el = n.matches(FLOATS) ? n : n.querySelector<HTMLElement>(':scope > .pop');
  return el?.dataset.state === 'open' ? el : null;
}

/** Draws a stand-in for `n` (which held the open pop-up `el`) where it was, for its way out. */
function standIn(n: HTMLElement, el: HTMLElement, before: Node | null) {
  if (document.documentElement.dataset.effects === 'off' || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  const g = n.cloneNode(true) as HTMLElement;
  const ge = n === el ? g : g.querySelector<HTMLElement>(':scope > .pop');
  if (!ge) return;
  // What was typed stays as it was; no id is said twice; nothing in it can be reached.
  const from = n.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('input, textarea');
  g.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>('input, textarea').forEach((f, i) => from[i] && (f as HTMLInputElement).type !== 'file' && (f.value = from[i].value));
  for (const x of [g, ...g.querySelectorAll('[id]')]) x.removeAttribute('id');
  g.dataset.ghost = '';
  g.inert = true;
  g.setAttribute('aria-hidden', 'true');
  ge.dataset.state = 'closed';
  document.body.insertBefore(g, before?.parentNode === document.body ? before : null);
  const anims = getComputedStyle(ge).animationName === 'none' ? [] : ge.getAnimations();
  if (!anims.length) return void g.remove();
  const end = setTimeout(() => g.remove(), LONGEST);
  void Promise.allSettled(anims.map((a) => a.finished)).then(() => {
    clearTimeout(end);
    g.remove();
  });
}

/** Starts watching (once): the key under each press, and each pop-up Bits UI puts on or takes off the page's body. */
export function installPopMotion() {
  if (started || typeof document === 'undefined' || typeof MutationObserver === 'undefined') return;
  started = true;
  window.addEventListener('keydown', () => { last = null; }, true);
  const animates = typeof Element.prototype.getAnimations === 'function';
  window.addEventListener(
    'pointerdown',
    (e) => {
      const key = (e.target as Element | null)?.closest?.('button, a, [role=button], [role=menuitem], [role=menuitemradio], [role=option], [role=tab], .k');
      if (!key) return void (last = null);
      const r = key.getBoundingClientRect();
      last = { x: r.left + r.width / 2, y: r.top + r.height / 2, t: performance.now() };
    },
    true,
  );
  new MutationObserver((list) => {
    for (const m of list) {
      for (const n of m.addedNodes) if (n instanceof HTMLElement && n.matches(DIALOGS) && !('ghost' in n.dataset)) aim(n);
      if (animates) for (const n of m.removedNodes) {
        const el = leftOpen(n);
        if (el) standIn(n as HTMLElement, el, m.nextSibling);
      }
    }
  }).observe(document.body, { childList: true });
}
