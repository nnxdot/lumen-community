// What every beam (ui/Beam.svelte, POLISH.md 70) shares, with no timer and no animation frame anywhere:
// - the budget for Calm, one working effect per screen: of the beams that are active now, the one with the highest
//   priority leads (a request's pulse over the composer's beam over a row's line; the first one to start of equals);
//   under Calm only the lead moves and the others are still edges; under Full all move; under Off none.
// - one IntersectionObserver for all of them: a beam off screen gets the class `bm-idle`, which pauses its animations
//   (`animation-play-state`), and loses it when it comes back.
// - one listener for the page being hidden: the root gets `data-page-hidden`, which pauses every beam.
// - and for the window losing focus (round 7): the root gets `data-window-away`, which holds a waiting request's
//   breath still. It is the one effect that can run with no agent working, for as long as a request waits; a window
//   left behind another (hours, overnight) then draws nothing, and it breathes again when the person comes back.
export type BeamTone = 'working' | 'waiting';
export type BeamSize = 'ring' | 'line';

/** Higher leads: a request that waits for you wins over a working composer, which wins over a row's line. */
export const PRIORITY = { waiting: 3, working: 2, line: 1 } as const;

let next = 1;
class Budget {
  /** The active beams: id to priority. */
  live = $state<Map<number, number>>(new Map());
  /** The leading beam's id, or 0. */
  get lead(): number {
    let best = 0,
      at = -1;
    for (const [id, p] of this.live) if (p > at) (best = id), (at = p);
    return best;
  }
  join(p: number): number {
    const id = next++;
    const m = new Map(this.live);
    m.set(id, p);
    this.live = m;
    return id;
  }
  leave(id: number) {
    if (!this.live.has(id)) return;
    const m = new Map(this.live);
    m.delete(id);
    this.live = m;
  }
}
export const budget = new Budget();

let io: IntersectionObserver | null = null;
function observer(): IntersectionObserver | null {
  if (io || typeof IntersectionObserver === 'undefined') return io;
  io = new IntersectionObserver((list) => {
    for (const e of list) e.target.classList.toggle('bm-idle', !e.isIntersecting);
  });
  return io;
}
let hiddenOn = false;
export function followHidden() {
  if (hiddenOn || typeof document === 'undefined') return;
  hiddenOn = true;
  const set = () => document.documentElement.toggleAttribute('data-page-hidden', document.hidden);
  document.addEventListener('visibilitychange', set);
  set();
  // Focus in a page inside the app (the Preview pane's frame) is still the app's.
  const away = (on: boolean) => document.documentElement.toggleAttribute('data-window-away', on);
  window.addEventListener('blur', () => queueMicrotask(() => away(document.activeElement?.tagName !== 'IFRAME')));
  window.addEventListener('focus', () => away(false));
  away(!document.hasFocus());
}

/** A pop-up that covers the whole app (Settings on a computer) holds every beam behind it still: the root gets
 *  `data-beam-covered` while one or more are open. Returns the way to uncover. */
let covers = 0;
export function cover(): () => void {
  if (typeof document === 'undefined') return () => {};
  covers += 1;
  document.documentElement.toggleAttribute('data-beam-covered', true);
  let done = false;
  return () => {
    if (done) return;
    done = true;
    covers -= 1;
    if (covers <= 0) {
      covers = 0;
      document.documentElement.toggleAttribute('data-beam-covered', false);
    }
  };
}

/** Watches an element: paused while off screen or while the page is hidden. Returns the way to stop. */
export function watchSeen(el: Element): () => void {
  followHidden();
  const o = observer();
  o?.observe(el);
  return () => {
    o?.unobserve(el);
    el.classList.remove('bm-idle');
  };
}

/** For a ring: the box it goes round, measured when it or its host changes size (a ResizeObserver, no polling). The
 *  turning square is sized to cover the box at every angle once stretched toward the box's shape, so the light's
 *  speed round a long, thin box (the composer) is evener than a plain conic's (it whips round the ends otherwise). */
export function fit(host: HTMLElement, ring: HTMLElement, target: () => HTMLElement | null): () => void {
  const put = () => {
    const t = target() ?? host;
    const w = t.offsetWidth,
      h = t.offsetHeight;
    if (!w || !h) return;
    const l = t === host ? 0 : t.offsetLeft,
      top = t === host ? 0 : t.offsetTop;
    const r = getComputedStyle(t).borderTopLeftRadius || '0px';
    // Stretched by k across, the square must reach the corners: (w / k)^2 + h^2 under its side squared.
    const k = Math.sqrt(Math.max(1, w / h));
    const s = Math.ceil(Math.hypot(w / k, h)) + 4;
    const st = ring.style;
    st.setProperty('--bl', l + 'px');
    st.setProperty('--bt', top + 'px');
    st.setProperty('--bw', w + 'px');
    st.setProperty('--bh', h + 'px');
    st.setProperty('--br', r);
    st.setProperty('--bs', s + 'px');
    st.setProperty('--bk', k.toFixed(3));
  };
  if (typeof ResizeObserver === 'undefined') {
    put();
    return () => {};
  }
  // No measure here: the observer's first report comes once the page is laid out and before it is painted, so the
  // ring is never drawn unsized. Measuring at once forced a layout in the middle of the change that put the beam on
  // the page (every J and K rebuilds the detail pane's composer and its beam): a second layout of the whole page each
  // time (round 7).
  const ro = new ResizeObserver(put);
  ro.observe(host);
  const t = target();
  if (t && t !== host) ro.observe(t);
  return () => ro.disconnect();
}
