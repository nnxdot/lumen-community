// Round 13 (lane phone, 10): a foldable's fold, as Android reports it, for the phone's and the Fold's pages. The
// shell (MainActivity.kt's Hinge) tells the page where the fold is, which way it runs and whether the device is half
// open (book mode with the fold up and down, tabletop with it across), at the start and whenever it changes; where the
// web view has the Viewport Segments API it is read from there too. The Fold's two pages then meet on the fold, in
// book mode and laid flat alike, so going into book mode and back moves nothing; a fold across the screen keeps the
// sheets below it. Written on the root as data-posture and a few lengths, only when something changes.

/** Where the fold is, in CSS pixels of the page, and how the device stands. */
export type Fold = { state: 'flat' | 'half'; orientation: 'vertical' | 'horizontal'; separating?: boolean; left: number; top: number; right: number; bottom: number };
export type Posture = 'flat' | 'book' | 'table';

export const posture = $state<{ kind: Posture; fold: Fold | null }>({ kind: 'flat', fold: null });

/** Book mode is a fold up and down with the device half open; tabletop, a fold across it. */
export function kindOf(f: Fold | null): Posture {
  if (!f || !(f.state === 'half' || f.separating)) return 'flat';
  return f.orientation === 'vertical' ? 'book' : 'table';
}

/** The Fold's left page and seam for a fold up and down: the seam (20 px, or the hinge where it is wider) centred on
 *  it, so neither page runs under the fold. Null where the fold is not up and down or not inside the page. */
export function splitAt(f: Fold | null, width: number): { left: number; seam: number } | null {
  if (!f || f.orientation !== 'vertical') return null;
  const seam = Math.max(20, Math.round(f.right - f.left));
  const left = Math.round((f.left + f.right) / 2 - seam / 2);
  if (left < 200 || left + seam > width - 200) return null;
  return { left, seam };
}

const num = (x: unknown) => (typeof x === 'number' && Number.isFinite(x) ? x : NaN);
/** What the shell sent, checked: anything else is no fold. */
export function readFold(x: unknown): Fold | null {
  if (!x || typeof x !== 'object') return null;
  const o = x as Record<string, unknown>;
  const f = { state: o.state === 'half' ? 'half' : 'flat', orientation: o.orientation === 'horizontal' ? 'horizontal' : 'vertical', separating: o.separating === true, left: num(o.left), top: num(o.top), right: num(o.right), bottom: num(o.bottom) } as Fold;
  return [f.left, f.top, f.right, f.bottom].some(Number.isNaN) || f.right < f.left || f.bottom < f.top ? null : f;
}

type Seg = { left: number; top: number; right: number; bottom: number };
/** The fold between two viewport segments (the browser's own API), as the shell would report it. */
export function foldOfSegments(segs: readonly Seg[] | undefined | null): Fold | null {
  if (!segs || segs.length !== 2) return null;
  const [a, b] = segs;
  if (b.left >= a.right - 1) return { state: 'half', orientation: 'vertical', separating: true, left: a.right, top: 0, right: b.left, bottom: Math.max(a.bottom, b.bottom) };
  if (b.top >= a.bottom - 1) return { state: 'half', orientation: 'horizontal', separating: true, left: 0, top: a.bottom, right: Math.max(a.right, b.right), bottom: b.top };
  return null;
}

let shellFold: Fold | null = null;
let installed = 0;
let off: (() => void) | null = null;

function apply() {
  const segs = (window as unknown as { viewport?: { segments?: Seg[] } }).viewport?.segments;
  const f = shellFold ?? foldOfSegments(segs);
  const kind = kindOf(f);
  const root = document.documentElement;
  const sp = splitAt(f, innerWidth);
  const was = root.dataset.posture ?? 'flat';
  posture.fold = f;
  posture.kind = kind;
  if (kind === 'flat') delete root.dataset.posture;
  else root.dataset.posture = kind;
  const set = (k: string, v: string | null) => (v === null ? root.style.removeProperty(k) : root.style.setProperty(k, v));
  set('--fold-l', sp ? `${sp.left}px` : null);
  set('--fold-s', sp ? `${sp.seam}px` : null);
  set('--fold-y', f && f.orientation === 'horizontal' ? `${Math.round(f.bottom)}px` : null);
  // Going into book mode and back: nothing of the page stays scrolled or shifted where it never scrolls.
  if (was !== (root.dataset.posture ?? 'flat')) unshift();
}
/** The phone's and the Fold's roots: fixed, and never scrolled sideways (what scrolls is inside them). */
const ROOTS = '.fd, .fd > .half, .ph';
/** The page's roots are fixed and never scroll; a focus or a resize mid-fold can still leave one offset. */
export function unshift() {
  for (const el of [document.scrollingElement, document.body, ...document.querySelectorAll('.fd, .fd > .half, .ph:not(.half)')]) {
    if (el && (el.scrollLeft || el.scrollTop)) el.scrollTo(0, 0);
  }
}

/** Listens while a phone's or a Fold's page shows; the shell's word wins over the browser's segments. */
export function installPosture() {
  if (installed++) return () => void --installed;
  const w = window as unknown as { __lumenFold?: (x: unknown) => void; LumenAndroid?: { fold?: () => string } };
  w.__lumenFold = (x) => {
    shellFold = readFold(x);
    apply();
  };
  try {
    const first = w.LumenAndroid?.fold?.();
    if (first) shellFold = readFold(JSON.parse(first));
  } catch {
    /* no fold */
  }
  const onResize = () => apply();
  addEventListener('resize', onResize);
  // Her picture after book mode: the left page drawn some 25 px to the left, inside its clipped box. Whatever moves
  // them (a focus, the browser keeping something in view while the page's width changes), the page's own roots never
  // scroll sideways: put back at once, as it happens (a scroll event, so nothing runs while nothing moves).
  const onScroll = (e: Event) => {
    const t = e.target;
    if (t === document) {
      if (scrollX) scrollTo(0, scrollY);
    } else if (t instanceof Element && t.scrollLeft && t.matches(ROOTS)) t.scrollLeft = 0;
  };
  document.addEventListener('scroll', onScroll, { capture: true, passive: true });
  apply();
  off = () => {
    removeEventListener('resize', onResize);
    document.removeEventListener('scroll', onScroll, { capture: true });
    delete w.__lumenFold;
    shellFold = null;
    apply();
  };
  return () => {
    if (--installed) return;
    off?.();
    off = null;
  };
}
