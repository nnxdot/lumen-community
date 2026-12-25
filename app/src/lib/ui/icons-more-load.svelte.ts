// The icons of the first script's screens that the first screens don't show (ui/icons-more.ts, made by
// tools/icons.mjs) load the first time one is drawn, or once the app is idle after its start, whichever comes first;
// Icon.svelte reads `more.v` so an icon drawn before they came draws itself when they do. One load, never again.
export const more = $state({ v: 0 });
let asked = false;
/** `name`: the icon that asked first, kept as `__lumenIconAsk` on the page so a checker can tell (r14solar: the first
 * screens never ask). */
export function needMore(name = ''): void {
  if (asked) return;
  asked = true;
  if (name) (globalThis as { __lumenIconAsk?: string }).__lumenIconAsk = name;
  void import('./icons-more').then(() => more.v++);
}
// Once the first screen is drawn (the app's `lumen-first-frame` mark) and the page is idle: never before, so the
// first load stays what the first screen needs.
if (typeof window !== 'undefined' && typeof PerformanceObserver !== 'undefined') {
  const idle = (window as Window & { requestIdleCallback?: (f: () => void, o?: { timeout: number }) => number }).requestIdleCallback;
  const go = () => (idle ? idle(() => needMore(), { timeout: 2000 }) : setTimeout(() => needMore(), 1200));
  if (performance.getEntriesByName('lumen-first-frame').length) go();
  else {
    const o = new PerformanceObserver((l) => {
      if (l.getEntriesByName('lumen-first-frame').length) {
        o.disconnect();
        go();
      }
    });
    o.observe({ type: 'mark' });
  }
}
