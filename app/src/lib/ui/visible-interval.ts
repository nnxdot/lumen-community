// Only for display clocks and refreshes. Engine subscriptions, jobs and connection timers stay live.
// Keep the original deadline on short hides. After a long hide, refresh once without replaying missed ticks.
export function visibleInterval(refresh: () => void, ms: number): () => void {
  const page = typeof document === 'undefined' ? undefined : document;
  let next = Date.now() + ms;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stopped = false;
  function schedule() {
    clearTimeout(timer);
    if (stopped || page?.hidden) return;
    const delay = Math.min(ms, next - Date.now());
    if (delay > 0) {
      timer = setTimeout(schedule, delay);
      return;
    }
    next = Date.now() + ms;
    timer = setTimeout(schedule, ms);
    refresh();
  }
  page?.addEventListener('visibilitychange', schedule);
  schedule();
  return () => {
    stopped = true;
    clearTimeout(timer);
    page?.removeEventListener('visibilitychange', schedule);
  };
}
