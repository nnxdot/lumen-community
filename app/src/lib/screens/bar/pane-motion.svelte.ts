// Round 27 (lane motion, item 83; drawing r27-notes/15-pane-motion.html, Sam's A, Slide): the thread's panes move in
// and out instead of appearing and going at once. A pane's slot keeps it on the page while it leaves, and tells the
// pane which way it is going (`data-pm` on its own element, pane-motion.css):
//   open      the pane pushes in from its edge (300 ms), the thread gives it room as it comes, its contents drift in
//             just after it;
//   close     quicker (220 ms), gathering speed, its contents leaving first;
//   swap-in,  Files and Preview share one place: one opening as the other closes only crossfades, nothing moves.
//   swap-out
// Reduce motion and Effects off make each a fade of 120 ms. A pane already open when its slot is made (another thread
// chosen, the window opened again) is simply there.
import { getContext, setContext, tick, untrack } from 'svelte';
import './pane-motion.css';

export type PanePhase = 'open' | 'close' | 'swap-in' | 'swap-out';
export interface PaneMotion {
  /** The pane is on the page (shown, or leaving). */
  live: boolean;
  /** Which way it is moving now, if it is. */
  phase: PanePhase | null;
}
/** Where a pane sits: beside the thread (Files, Preview) or under it (the terminal). */
export type PanePlace = 'side' | 'foot';

/** How long each phase is kept on the pane: past the drawing's longest (300 ms and the contents' 70 ms delay). */
export const OPEN_MS = 420;
/** The pane leaves the page once its way out has played (220 ms). */
export const CLOSE_MS = 230;

const KEY = Symbol('pane-motion');
/** The pane's own element reads which way it is moving (TerminalPane, PreviewPane, FilesPane). */
export const paneMotionHere = (): PaneMotion | undefined => getContext<PaneMotion | undefined>(KEY);

/** What changed in one place of one thread during this turn of the page, to find a swap. */
const turn = new Map<string, { m: PaneMotion; kind: 'open' | 'close'; re: (p: PanePhase) => void }[]>();

/** Made by a pane's slot as it starts: follows `want` (the pane is to show) and keeps the pane while it leaves. */
export function paneMotion(thread: () => string, place: PanePlace, want: () => boolean): PaneMotion {
  const m = $state<PaneMotion>({ live: untrack(want), phase: null });
  let timer: ReturnType<typeof setTimeout> | null = null;
  const phase = (p: PanePhase) => {
    if (timer) clearTimeout(timer);
    m.phase = p;
    const leaving = p === 'close' || p === 'swap-out';
    timer = setTimeout(
      () => {
        timer = null;
        m.phase = null;
        if (leaving) m.live = false;
      },
      typeof window !== 'undefined' && (document.documentElement.dataset.effects === 'off' || window.matchMedia?.('(prefers-reduced-motion: reduce)').matches)
        ? 140
        : leaving ? CLOSE_MS : OPEN_MS,
    );
  };
  $effect(() => {
    const w = want();
    untrack(() => {
      const shown = m.live && m.phase !== 'close' && m.phase !== 'swap-out';
      if (w === shown) return;
      const kind = w ? 'open' : 'close';
      if (w) m.live = true;
      phase(kind);
      // Files and Preview: one opening as the other closes in the same turn is a swap. Looked at once both slots have
      // had their say (they hear of it in the same turn, in either order), before anything is drawn.
      const key = `${thread()}\u0000${place}`;
      const list = turn.get(key) ?? [];
      if (!list.length) {
        turn.set(key, list);
        queueMicrotask(() =>
          queueMicrotask(() => {
            turn.delete(key);
            if (list.some((x) => x.kind === 'open') && list.some((x) => x.kind === 'close')) for (const x of list) x.re(x.kind === 'open' ? 'swap-in' : 'swap-out');
          }),
        );
      }
      list.push({ m, kind, re: phase });
    });
  });
  $effect(() => () => {
    if (timer) clearTimeout(timer);
  });
  setContext(KEY, m);
  return m;
}

type VT = { ready: Promise<void>; finished: Promise<void>; updateCallbackDone: Promise<void> };
type WithVT = Document & { startViewTransition?: (cb: () => Promise<void> | void) => VT };
/** Side by Side is no pane but the detail turned into columns: going in, the columns push in from the window's edge
 *  over the thread as it was (300 ms); coming out, they go back to that edge, quicker (220 ms). One View Transition
 *  over the page, where the web view has them; at once where it hasn't, and a 120 ms fade under Reduce motion or
 *  Effects off. `ready` answers once the new layout is on the page. */
export async function sideSwitch(into: boolean, change: () => unknown, ready: () => boolean) {
  const d = typeof document === 'undefined' ? null : (document as WithVT);
  if (!d?.startViewTransition || d.visibilityState === 'hidden' || /[?&]still=1/.test(location.search)) return void change();
  const root = d.documentElement;
  const soft = root.getAttribute('data-effects') === 'off' || matchMedia('(prefers-reduced-motion: reduce)').matches;
  root.setAttribute('data-pm-vt', soft ? 'fade' : into ? 'in' : 'out');
  const vt = d.startViewTransition(async () => {
    change();
    await tick();
    // The columns' screen is loaded the first time: waited for, a little.
    for (let i = 0; i < 20 && !ready(); i++) await new Promise((r) => setTimeout(r, 16));
  });
  const done = () => root.removeAttribute('data-pm-vt');
  vt.finished.then(done, done);
  vt.ready.then(() => {
    if (soft) {
      root.animate({ opacity: [0, 1] }, { duration: 120, easing: 'ease', pseudoElement: '::view-transition-new(root)' });
      root.animate({ opacity: [1, 0] }, { duration: 120, easing: 'ease', pseudoElement: '::view-transition-old(root)' });
    } else if (into) root.animate({ clipPath: ['inset(0 0 0 100%)', 'inset(0 0 0 0)'] }, { duration: 300, easing: 'cubic-bezier(.2,.8,.2,1)', pseudoElement: '::view-transition-new(root)' });
    else root.animate({ clipPath: ['inset(0 0 0 0)', 'inset(0 0 0 100%)'] }, { duration: 220, easing: 'cubic-bezier(.4,0,1,1)', pseudoElement: '::view-transition-old(root)' });
  }, done);
}
