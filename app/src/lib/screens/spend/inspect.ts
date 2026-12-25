/** Let a finger scrub adjacent columns without blocking vertical page scrolling. */
export function inspect(plot: HTMLElement, choose: (index: number) => void) {
  let active: number | undefined;
  const move = (event: PointerEvent) => {
    if (active !== event.pointerId) return;
    const bars = plot.querySelectorAll('button');
    if (!bars.length) return;
    const start = bars[0].getBoundingClientRect().left;
    const end = bars[bars.length - 1].getBoundingClientRect().right;
    if (end > start) choose(Math.max(0, Math.min(bars.length - 1, Math.floor((event.clientX - start) * bars.length / (end - start)))));
  };
  const down = (event: PointerEvent) => {
    if (!event.isPrimary || event.button !== 0) return;
    active = event.pointerId;
    plot.setPointerCapture(active);
    move(event);
  };
  const end = (event: PointerEvent) => {
    if (event.pointerId === active) active = undefined;
  };
  plot.style.touchAction = 'pan-y pinch-zoom';
  plot.addEventListener('pointerdown', down);
  plot.addEventListener('pointermove', move);
  plot.addEventListener('lostpointercapture', end);
  return { destroy() {
    plot.removeEventListener('pointerdown', down);
    plot.removeEventListener('pointermove', move);
    plot.removeEventListener('lostpointercapture', end);
  } };
}
