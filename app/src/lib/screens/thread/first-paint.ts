// Round 10 (lane r10-thread): the thread's pane is not in the first script. At start it waits until the first screen
// (the list, and the thread's bar over an empty conversation area) is drawn: the app's own fonts ready (they block
// text until then), then the next frame on screen. That moment is marked `lumen-first-frame` (checks/pperf.mjs and
// perf.mjs count the first script as what was fetched before it). Only promises and two animation frames, once: idle
// stays at zero. Every later selection loads the pane at once.
let done = typeof requestAnimationFrame === 'undefined';
let waiting: Promise<void> | null = null;
export const FIRST_FRAME = 'lumen-first-frame';
export function afterFirstPaint(): Promise<void> {
  if (done) return Promise.resolve();
  return (waiting ??= (async () => {
    try {
      await document.fonts?.ready;
    } catch {
      /* no font loading API: the frames alone */
    }
    await new Promise<void>((r) => requestAnimationFrame(() => requestAnimationFrame(() => r())));
    done = true;
    try {
      performance.mark(FIRST_FRAME);
    } catch {
      /* no User Timing: nothing to mark */
    }
  })());
}
