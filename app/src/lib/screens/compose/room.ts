// Round 9, lane turnui: room for the message box on a phone and the Fold. The box (with a long thread's strip above it)
// is as tall as its words make it, so its height is written on the page as `--pcomp-h` for the conversation's room
// under its last row, by a size observer: no timer. And a toast is placed 10 px above the box (p12), updated as the
// keyboard opens and the draft grows.

/** On the box's own wrapper (`.pcomp`): its height on the page it is on. */
export function boxRoom(el: HTMLElement) {
  const page = el.parentElement;
  if (!page || typeof ResizeObserver === 'undefined') return;
  const put = () => page.style.setProperty('--pcomp-h', `${Math.round(el.offsetHeight)}px`);
  const ro = new ResizeObserver(put);
  ro.observe(el);
  put();
  return {
    destroy() {
      ro.disconnect();
      page.style.removeProperty('--pcomp-h');
    },
  };
}

/** On a phone's or the Fold's toast: 10 px above the message box of the page it shows on, where there is one. */
export function aboveBox(el: HTMLElement) {
  const page = el.closest('.ph');
  // Round 26 (33): from the top of what stands over the box too (the waiting line, a long thread's strip), which the
  // beam's wrapper holds with it.
  const box = page?.querySelector<HTMLElement>('.pcomp .bmh, .pcomp .comp');
  if (!page || !box || !box.offsetParent) return;
  const place = () => {
    const top = box.getBoundingClientRect().top;
    const bottom = page.getBoundingClientRect().bottom;
    el.style.bottom = top > 0 && top < bottom ? Math.round(bottom - top + 10) + 'px' : '';
  };
  place();
  const ro = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(place);
  ro?.observe(box);
  ro?.observe(page);
  window.visualViewport?.addEventListener('resize', place);
  return {
    destroy() {
      ro?.disconnect();
      window.visualViewport?.removeEventListener('resize', place);
    },
  };
}
