// Independent thresholds keep a bouncing list from toggling the bar at every pixel.
export function barTravel(start: number) {
  let anchor = start;
  let tucked = false;
  return (top: number, end: number, reveal = false) => {
    const y = Math.max(0, Math.min(top, end));
    if (reveal || y <= 32 || y >= end - 4) {
      tucked = false;
      anchor = y;
    } else if (tucked) {
      anchor = Math.max(anchor, y);
      if (anchor - y >= 12) { tucked = false; anchor = y; }
    } else {
      anchor = Math.min(anchor, y);
      if (y >= 80 && y - anchor >= 42) { tucked = true; anchor = y; }
    }
    return tucked;
  };
}

export function followList(bar: HTMLElement) {
  const list = bar.parentElement?.querySelector<HTMLElement>(':scope > .plist');
  if (!list) return;
  const travel = barTravel(list.scrollTop);
  const update = (force: boolean) => {
    const show = force || !!bar.querySelector(':focus-visible');
    bar.classList.toggle('tucked', travel(list.scrollTop, list.scrollHeight - list.clientHeight, show));
  };
  const scroll = () => update(false);
  const reveal = () => update(true);
  list.addEventListener('scroll', scroll, { passive: true });
  bar.addEventListener('focusin', reveal);
  window.addEventListener('resize', reveal);
  return () => {
    list.removeEventListener('scroll', scroll);
    bar.removeEventListener('focusin', reveal);
    window.removeEventListener('resize', reveal);
    bar.classList.remove('tucked');
  };
}
