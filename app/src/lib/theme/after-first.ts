// THEMES.md: the theme module loads once the first screen is drawn (the app's `lumen-first-frame` mark), as the extra
// icons wait for it (ui/icons-more-load.svelte.ts), so the first load stays what the first screen needs; a
// page that never draws that mark (a phone's Connect screen) loads it after `most` ms.
export function afterFirstFrame(fn: () => void, most = 4000): () => void {
  let done = false;
  const run = () => {
    if (done) return;
    done = true;
    o?.disconnect();
    clearTimeout(t);
    // Right after it, not at idle: what loads with the start is counted with the start, not with the first screen a
    // person opens next (Settings).
    setTimeout(fn, 0);
  };
  let o: PerformanceObserver | null = null;
  const t = setTimeout(run, most);
  if (performance.getEntriesByName('lumen-first-frame').length) run();
  else if (typeof PerformanceObserver !== 'undefined') {
    o = new PerformanceObserver((l) => l.getEntriesByName('lumen-first-frame').length && run());
    o.observe({ type: 'mark' });
  }
  return () => {
    done = true;
    o?.disconnect();
    clearTimeout(t);
  };
}
