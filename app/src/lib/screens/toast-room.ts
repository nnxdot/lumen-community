// How far a thread's composer reaches up from the window's foot, as `--toast-room` on the root, so a toast stands
// above it rather than over its keys (round 7). Measured by a size observer and on a window resize: no timer.
let owner: HTMLElement | null = null;
export function toastRoom(el: HTMLElement) {
  const root = document.documentElement;
  const put = () => {
    if (owner !== el) return;
    root.style.setProperty('--toast-room', `${Math.max(0, Math.round(innerHeight - el.getBoundingClientRect().top))}px`);
  };
  owner = el;
  put();
  const ro = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(put);
  ro?.observe(el);
  addEventListener('resize', put);
  return {
    destroy() {
      ro?.disconnect();
      removeEventListener('resize', put);
      if (owner === el) {
        owner = null;
        root.style.removeProperty('--toast-room');
      }
    },
  };
}
