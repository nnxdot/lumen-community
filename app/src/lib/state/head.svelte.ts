// What the thread on screen shows of itself, for the parts around its conversation (Next/docs/reports/R4-THREAD.md):
// whether its head (POLISH.md 15) is in view, so the top bar's crumb leaves out the title the head already shows; and,
// once scrolled up in a working thread, the way back to where the agent writes (45). Set by the conversation on
// scroll and by an IntersectionObserver, never by a timer.
class ThreadView {
  /** The thread whose head is in view now, or null. */
  headIn = $state<string | null>(null);
  /** The thread whose conversation is scrolled up from its end, or null. */
  away = $state<string | null>(null);
  /** Takes the conversation on screen to its end. */
  toEnd: (() => void) | null = null;
}
export const view = new ThreadView();
