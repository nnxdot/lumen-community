// The lists' motion code (POLISH.md 74 and 76, motion/): not in the first script. Fetched while the page is idle after
// the first paint (preloadWhenIdle), or when a list first needs it, whichever comes first.
export const motion = $state<{ arrivals: typeof import('../motion/arrivals.svelte') | null; lift: typeof import('../motion/lift') | null }>({ arrivals: null, lift: null });
let p: Promise<void> | null = null;
export function loadMotion() {
  p ??= Promise.all([import('../motion/arrivals.svelte'), import('../motion/lift')]).then(([a, l]) => {
    motion.arrivals = a;
    motion.lift = l;
  });
  return p;
}
