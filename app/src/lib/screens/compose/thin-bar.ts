// Round 27 (lane picker, Sam's 79: "no scroll bar"). The app hides every scroll bar (styles/inbox.css), and a Mac's
// own come and go; the picker's lists (the agents, the models) show a thin bar of their own wherever they are longer
// than their room, drawn by the theme (r27-picker.css `.mthumb`, the theme's control colour), that can be dragged.
// It sits in the list's parent (which is `position: relative`), at the list's right edge, over its padding.

/** A Svelte action: a thin scroll bar for `el`, a list that scrolls up and down. */
export function thinBar(el: HTMLElement) {
  const host = el.parentElement;
  if (!host) return {};
  const bar = document.createElement('span');
  bar.className = 'mthumb';
  bar.setAttribute('aria-hidden', 'true');
  bar.hidden = true;
  host.appendChild(bar);
  let raf = 0;
  /** The thumb's height and the room it moves in, for the list as it is now. */
  const sizes = () => {
    const track = Math.max(0, el.clientHeight - 8);
    const h = Math.max(24, (track * el.clientHeight) / Math.max(1, el.scrollHeight));
    return { track, h, over: el.scrollHeight - el.clientHeight };
  };
  const place = () => {
    raf = 0;
    const { track, h, over } = sizes();
    bar.hidden = over <= 1 || track < 30;
    if (bar.hidden) return;
    const y = ((track - h) * el.scrollTop) / over;
    bar.style.top = `${el.offsetTop + 4 + y}px`;
    bar.style.height = `${h}px`;
    bar.style.left = `${el.offsetLeft + el.clientWidth - 7}px`;
  };
  const later = () => {
    if (!raf) raf = requestAnimationFrame(place);
  };
  el.addEventListener('scroll', later, { passive: true });
  const ro = new ResizeObserver(later);
  ro.observe(el);
  const mo = new MutationObserver(later);
  mo.observe(el, { childList: true, subtree: true });
  // Dragged: the list follows the pointer, the thumb's travel standing for the whole list's.
  let drag: { y: number; top: number; per: number } | null = null;
  const down = (e: PointerEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const { track, h, over } = sizes();
    drag = { y: e.clientY, top: el.scrollTop, per: over / Math.max(1, track - h) };
    bar.setPointerCapture(e.pointerId);
    bar.classList.add('on');
  };
  const move = (e: PointerEvent) => {
    if (drag) el.scrollTop = drag.top + (e.clientY - drag.y) * drag.per;
  };
  const up = () => {
    drag = null;
    bar.classList.remove('on');
  };
  bar.addEventListener('pointerdown', down);
  bar.addEventListener('pointermove', move);
  bar.addEventListener('pointerup', up);
  bar.addEventListener('pointercancel', up);
  later();
  return {
    destroy() {
      if (raf) cancelAnimationFrame(raf);
      ro.disconnect();
      mo.disconnect();
      el.removeEventListener('scroll', later);
      bar.remove();
    },
  };
}
