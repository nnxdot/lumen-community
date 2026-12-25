// The selected card that slides (POLISH.md 76), for ui/VList.svelte, and when motion is off for the lists' motion
// (74): loaded just after a list is first drawn, so the first script carries none of it.

/** Motion is off: the person asked for less of it, or the app's Effects are off (`data-effects="off"`). */
export function motionOff() {
  if (typeof document === 'undefined') return true;
  if (document.documentElement.dataset.effects === 'off') return true;
  return typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
}

const running = new WeakMap<HTMLElement, Animation>();

/** One card (`lift`, behind the rows of the list `el`) slides from the row keyed `was` to the row keyed `now`, by
 *  transform alone: `translateY`, and `scaleY` for rows of different heights, 200 ms ease-out. It takes the new row's
 *  look (`card` is the element in a row that carries the lift) and hides when it lands, the row's own lift under it.
 *  Nothing where either row is not drawn, or when motion is off. */
export function slide(el: HTMLElement, lift: HTMLElement, card: string, was: string, now: string) {
  // Round 16 (lane phosphor): under the dissolve (data-look-motion) the selection does not slide; it dithers in where it is.
  if (motionOff() || document.documentElement.dataset.lookMotion === 'dissolve') return;
  const row = (key: string) => [...el.children].find((c) => (c as HTMLElement).dataset.vk === key)?.querySelector<HTMLElement>(card) ?? null;
  const from = row(was),
    to = row(now);
  const previous = running.get(lift);
  if (!from || !to) return previous?.cancel();
  const live = previous?.playState === 'running' ? lift.getBoundingClientRect() : null;
  previous?.cancel();
  el.classList.remove('sliding');
  const cs = getComputedStyle(to);
  const base = el.getBoundingClientRect(),
    a = live?.height ? live : from.getBoundingClientRect(),
    b = to.getBoundingClientRect();
  if (!b.height || Math.abs(b.top - a.top) > el.clientHeight) return;
  const s = lift.style;
  s.left = `${b.left - base.left}px`;
  s.width = `${b.width}px`;
  s.height = `${b.height}px`;
  s.borderRadius = cs.borderRadius;
  s.background = cs.backgroundColor;
  s.boxShadow = cs.boxShadow;
  el.classList.add('sliding');
  const anim = lift.animate(
    [{ transform: `translateY(${a.top - base.top}px) scaleY(${a.height / b.height})` }, { transform: `translateY(${b.top - base.top}px) scaleY(1)` }],
    { duration: 200, easing: 'cubic-bezier(0.23, 1, 0.32, 1)', fill: 'forwards' },
  );
  running.set(lift, anim);
  const end = () => {
    if (running.get(lift) !== anim) return;
    running.delete(lift);
    el.classList.remove('sliding');
    anim.cancel();
  };
  anim.onfinish = end;
  anim.oncancel = end;
}

export function stop(lift: HTMLElement | undefined) {
  if (lift) running.get(lift)?.cancel();
}

const num = (s: string) => parseFloat(s.replace(/[^0-9.]/g, ''));
/** 75: the number in `node` rolls from `from` to `to`: each digit that changed in a clipped column (`.cd`), the new
 *  digit sliding in by a CSS animation and the old one, its `::before`, out the other way. Plain text again when the
 *  roll lands; a newer roll replaces this one. */
export function roll(node: HTMLElement, from: string, to: string) {
  const up = num(to) > num(from);
  if (motionOff() || !(up || num(to) < num(from))) return void (node.textContent = to);
  const f = [...from],
    t = [...to];
  let last: HTMLElement | null = null;
  const parts = t.map((ch, i) => {
    const oc = f[f.length - (t.length - i)];
    if (oc === undefined || oc === ch || !/\d/.test(ch) || !/\d/.test(oc)) return ch;
    const cd = document.createElement('span');
    const d = document.createElement('span');
    cd.className = 'cd';
    d.className = up ? 'cdi up' : 'cdi dn';
    d.dataset.was = oc;
    d.textContent = ch;
    cd.append(d);
    return (last = d), cd;
  });
  if (!last) return void (node.textContent = to);
  node.replaceChildren(...parts);
  const done = () => {
    if (node.textContent === to && node.firstElementChild) node.textContent = to;
  };
  (last as HTMLElement).addEventListener('animationend', done, { once: true });
  (last as HTMLElement).addEventListener('animationcancel', done, { once: true });
}
