// The phone's and the Fold's gestures (UI-RULES.md section 9), ported from the prototype's pass 5 and pass 6.
// Track phase: the element is the finger; its transform is written straight to it, nothing else, no layout read
// per move. Release phase: a spring seeded with the finger's speed, in Apple's two numbers (a damping ratio and a
// response). Anything in flight can be caught again and follows the finger from where it is. No animation frame
// runs when nothing moves.
import { ICONS } from '../ui/icons';
import { holdBack } from './back-stack.svelte';
import { dissolveIn } from '../phosphor/look.svelte';

const reduced = () => (typeof document !== 'undefined' && document.documentElement.dataset.effects === 'off') || typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
const svg = (name: string, size: number) => `<svg class="ic" viewBox="0 0 24 24" width="${size}" height="${size}" style="width:${size}px;height:${size}px" aria-hidden="true">${ICONS[name] ?? ''}</svg>`;

/** Apple's rubber band: the further past the edge, the less the element follows. */
export const band = (over: number, dim: number, c = 0.55) => (over * dim * c) / (dim + c * Math.abs(over));
/** Follows 1:1 up to max, then rubber-bands. */
export const rubber = (d: number, max: number, dim: number) => (Math.abs(d) <= max ? d : Math.sign(d) * (max + band(Math.abs(d) - max, dim)));
/** Where a flick is heading (Apple's projection, deceleration 0.99): v in px per ms. */
export const project = (v: number, d = 0.99) => (v * d) / (1 - d);

interface Moving {
  stop(): void;
}
const springs = new WeakMap<Element, Moving>();
/** Frames the springs drew, for the checkers. */
export const gestureStats = { frames: 0, running: 0 };

/**
 * A spring from `from` to `to`, starting at v0 px/ms; `set` writes each value. Mass 1: stiffness (2π/response)²,
 * damping 2·ratio·√stiffness. Calls done when it rests.
 */
export function spring(el: Element, from: number, to: number, v0: number, set: (x: number) => void, done?: () => void, ratio = 1, response = 0.3) {
  stopSpring(el);
  if (reduced()) {
    set(to);
    done?.();
    return;
  }
  const k = ((2 * Math.PI) / response) ** 2;
  const c = 2 * ratio * Math.sqrt(k);
  let x = from;
  let v = v0 * 1000;
  let last = performance.now();
  let id = 0;
  gestureStats.running++;
  const end = () => {
    cancelAnimationFrame(id);
    springs.delete(el);
    gestureStats.running--;
  };
  const step = (now: number) => {
    gestureStats.frames++;
    const dt = Math.min(0.032, (now - last) / 1000);
    last = now;
    // Integrated in small steps so a long frame cannot overshoot a critically damped spring.
    for (let t = 0; t < dt; t += 0.004) {
      const h = Math.min(0.004, dt - t);
      const a = -k * (x - to) - c * v;
      v += a * h;
      x += v * h;
    }
    if (Math.abs(x - to) < 0.4 && Math.abs(v) < 12) {
      set(to);
      end();
      done?.();
      return;
    }
    set(x);
    id = requestAnimationFrame(step);
  };
  id = requestAnimationFrame(step);
  springs.set(el, { stop: end });
}
export function stopSpring(el: Element) {
  springs.get(el)?.stop();
}

/** The pointer's samples, for the speed of the last 100 ms. */
class Track {
  pts: [number, number][] = [];
  add(t: number, d: number) {
    this.pts.push([t, d]);
    if (this.pts.length > 8) this.pts.shift();
  }
  /** px per ms over the last 100 ms of the gesture: a finger that stopped has no speed. */
  speed(now: number) {
    const p = this.pts.filter((q) => now - q[0] < 100);
    if (p.length < 2) return 0;
    const a = p[0],
      b = p[p.length - 1];
    return (b[1] - a[1]) / Math.max(1, b[0] - a[0]);
  }
}

/** A click right after a drag is not a tap. */
function swallowNextClick(node: HTMLElement) {
  const eat = (e: Event) => {
    e.stopPropagation();
    e.preventDefault();
  };
  node.addEventListener('click', eat, { capture: true, once: true });
  setTimeout(() => node.removeEventListener('click', eat, { capture: true }), 80);
}

export interface SwipeOptions {
  onDone: () => Promise<unknown> | void;
  onSnooze: () => Promise<unknown> | void;
  onArchive?: () => Promise<unknown> | void;
  /** Round 23 (Sam's 12): a short swipe right, let go before Done's line, pins or unpins; the row comes home. */
  onPin?: () => Promise<unknown> | void;
  words: { done: string; snooze: string; pin?: string };
}
/** Round 23: a short swipe right pins between these shares of the row's width; past PIN_TO it is Done. */
const PIN_FROM = 0.2;
const PIN_TO = 0.5;

/**
 * A row that swipes: right is Done (green, a check), left is Snooze (amber, a clock). It needs 10 px of sideways
 * travel to start, and a vertical drag never starts it. It commits when where the flick is heading lies past half
 * the row; past that line the icon grows and, on Android, one 8 ms vibration fires.
 */
export function swipe(node: HTMLElement, opts: SwipeOptions) {
  let o = opts;
  let g: { id: number; x0: number; y0: number; base: number; lock: 'x' | 'none' | null; track: Track; w: number } | null = null;
  let pos = 0;
  let bg: HTMLDivElement | null = null;
  let armed = false;
  let leaving = false;
  // Unlike Snooze, Archive must be armed by actual travel, never velocity.
  let archiveArmed = false;

  const write = (x: number) => {
    pos = x;
    node.style.transform = x ? `translateX(${x}px)` : '';
    if (bg) {
      bg.classList.toggle('right', x > 0);
      bg.classList.toggle('left', x < 0);
      const w = g?.w ?? node.offsetWidth;
      // Round 23: between the pin's line and Done's, the background says Pin.
      bg.classList.toggle('pin', !!o.onPin && x > w * PIN_FROM && x <= w * PIN_TO);
      if (g) {
        archiveArmed = !!o.onArchive && x <= -w * 0.72;
        bg.classList.toggle('archive', archiveArmed);
      }
      const now = Math.abs(x) > w * 0.5;
      if (now !== armed) {
        armed = now;
        bg.classList.toggle('armed', now);
        // One tick, on the frame it arms, and only while the finger is down.
        if (now && g) try {
          navigator.vibrate?.(8);
        } catch {
          /* no vibration */
        }
      }
    }
  };
  const makeBg = () => {
    if (bg) return;
    bg = document.createElement('div');
    bg.className = 'swbg';
    bg.setAttribute('aria-hidden', 'true');
    bg.innerHTML = `<span class="sd">${svg('circle-check', 20)}${o.words.done}</span>${o.onPin ? `<span class="sp">${svg('pin', 20)}${o.words.pin ?? ''}</span>` : ''}<span class="ss">${o.words.snooze}${svg('clock', 20)}</span>`;
    node.parentElement?.insertBefore(bg, node);
  };
  const clean = () => {
    node.classList.remove('dragging');
    write(0);
    bg?.remove();
    bg = null;
    archiveArmed = false;
    armed = false;
  };

  const down = (e: PointerEvent) => {
    if (e.button > 0 || !e.isPrimary) return;
    // Caught in flight: it stops where it is and follows the finger from there.
    stopSpring(node);
    if (leaving) leaving = false;
    g = { id: e.pointerId, x0: e.clientX, y0: e.clientY, base: pos, lock: null, track: new Track(), w: node.offsetWidth || 1 };
    if (pos) {
      g.lock = 'x';
      try {
        node.setPointerCapture(e.pointerId);
      } catch {
        /* not capturable */
      }
    }
  };
  const move = (e: PointerEvent) => {
    if (!g || e.pointerId !== g.id) return;
    const dx = e.clientX - g.x0,
      dy = e.clientY - g.y0;
    if (!g.lock) {
      if (Math.hypot(dx, dy) < 10) return;
      g.lock = Math.abs(dx) > Math.abs(dy) * 1.2 ? 'x' : 'none';
      if (g.lock === 'none') return void (g = null);
      try {
        node.setPointerCapture(e.pointerId);
      } catch {
        /* not capturable */
      }
      makeBg();
      node.classList.add('dragging');
    }
    g.track.add(e.timeStamp, dx);
    write(rubber(g.base + dx, g.w * 0.82, g.w));
  };
  const up = (e: PointerEvent) => {
    if (!g || e.pointerId !== g.id) return;
    const done = g;
    g = null;
    if (!done.lock || done.lock === 'none') return;
    swallowNextClick(node);
    const v = done.track.speed(e.timeStamp);
    const x = pos,
      w = done.w;
    const end = x + project(v);
    const commit = e.type === 'pointerup' && Math.abs(end) > w * 0.5 && Math.sign(end) === Math.sign(x) && Math.abs(x) > 24;
    // Round 23: let go in the pin's band (and not flung on past Done's line): it pins or unpins, and comes home.
    if (!commit && o.onPin && e.type === 'pointerup' && x > w * PIN_FROM && x <= w * PIN_TO) {
      void o.onPin();
      return spring(node, x, 0, v, write, clean, 1, 0.3);
    }
    // Back home: critically damped, so it never overshoots into the other side's colour.
    if (!commit) return spring(node, x, 0, v, write, clean, 1, 0.3);
    const dir = Math.sign(x);
    const archive = dir < 0 && archiveArmed;
    const act = () => {
      leaving = false;
      const r = dir > 0 ? o.onDone() : archive ? o.onArchive?.() : o.onSnooze();
      // The row leaves the list when the engine says so; if it is still here a moment later, it comes back.
      void Promise.resolve(r).finally(() =>
        setTimeout(() => {
          if (node.isConnected && !g) {
            clean();
            if (!reduced()) node.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 });
          }
        }, 400),
      );
    };
    leaving = true;
    if (reduced()) {
      clean();
      act();
      return;
    }
    // Off the screen at the finger's speed, on a spring: caught again before it is gone, it stays.
    spring(node, x, dir * (w + 40), v, write, () => leaving && act(), 1, 0.25);
  };

  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', up);
  return {
    update(next: SwipeOptions) {
      o = next;
    },
    destroy() {
      stopSpring(node);
      bg?.remove();
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', up);
      node.removeEventListener('pointercancel', up);
    },
  };
}

export interface SheetOptions {
  /** Called when the sheet is dragged or flicked away: the sheet is already off the screen. */
  onClose: () => void;
  /** The scrim whose opacity follows the drag. */
  scrim: () => HTMLElement | null | undefined;
  /** Round 13: Back closes the sheet while it shows (back-stack); false where the app counts it already. */
  back?: boolean;
}

/**
 * Round 15 (2): a flick down faster than this, in px per ms (500 px a second), closes a sheet however short the drag
 * was, so a tall sheet (a Fold's thread More) is thrown away without reaching its top.
 */
export const SHEET_FLING = 0.5;
/** Whether a sheet let go at `y` px down, moving at `v` px per ms, closes: far enough on its projection, or flung. */
export const sheetCloses = (y: number, v: number, h: number) => y > 8 && (v >= SHEET_FLING || y + project(v) > h * 0.4);

/** The element between `t` and the sheet (the sheet included) that scrolls up and down now, if any. */
function scrollerIn(node: HTMLElement, t: Element | null): HTMLElement | null {
  for (let el = t instanceof HTMLElement ? t : (t?.parentElement ?? null); el; el = el.parentElement) {
    if (el.scrollHeight > el.clientHeight + 1) {
      const oy = getComputedStyle(el).overflowY;
      if (oy === 'auto' || oy === 'scroll') return el;
    }
    if (el === node) break;
  }
  return null;
}

/**
 * A sheet: it rises in 400 ms on the drawer curve; drag it down to close, the scrim's opacity following; it closes
 * on the same projection past 40% of its height, or on a flick down of SHEET_FLING or faster (round 15), else springs
 * home at 0.8 and 0.3 s. Dragged up it rubber-bands.
 *
 * Round 15 (2): a real finger is read from touch events, anywhere on the sheet. The browser cancels a finger's pointer
 * events the moment a list under it starts to scroll, so before, a sheet whose list scrolled could be dragged by its
 * top only. Touch events go on through a scroll: a list at its top hands a downward drag to the sheet, from the start
 * or partway through the gesture, and the sheet hands it back when it is pushed home again. A mouse, a pen and a
 * checker's own pointer events keep the pointer path, which leaves a scrolling list to scroll.
 */
export function sheet(node: HTMLElement, opts: SheetOptions) {
  let o = opts;
  let pos = 0;
  type Drag = { y0: number; x0: number; base: number; lock: 'y' | 'list' | 'none' | null; track: Track; h: number; sc: HTMLElement | null; last: number };
  let g: (Drag & { id: number }) | null = null;
  let tg: (Drag & { id: number }) | null = null;
  let rise: Animation | null = null;
  // Let go of Back as the sheet starts to leave (its outro), so the history does not count a sheet already closing.
  const release = o.back === false ? () => {} : holdBack(() => o.onClose());
  node.addEventListener('outrostart', release, { once: true });
  // Round 16 (lane phosphor): under a theme whose motion is the dissolve, the sheet dissolves in where it stands.
  if (dissolveIn(node)) {
    /* phosphor.css */
  } else if (!reduced()) {
    rise = node.animate([{ transform: 'translateY(100%)' }, { transform: 'none' }], { duration: 400, easing: 'cubic-bezier(.32,.72,0,1)' });
    rise.finished.then(
      () => (rise = null),
      () => (rise = null),
    );
  } else node.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 150 });
  const held = () => g ?? tg;
  const write = (y: number) => {
    pos = y;
    node.style.transform = y ? `translateY(${y}px)` : '';
    const s = o.scrim();
    const d = held();
    if (s) s.style.opacity = d || y > 0 ? String(Math.max(0, Math.min(1, 1 - y / (d?.h ?? node.offsetHeight)))) : '';
  };
  /** Caught in flight, rising or springing: it stays where it is now and follows the finger from there. */
  const catchIt = () => {
    if (rise) {
      const m = new DOMMatrixReadOnly(getComputedStyle(node).transform);
      rise.cancel();
      rise = null;
      write(m.m42);
    }
    stopSpring(node);
  };
  const start = (x: number, y: number, t: Element | null): Drag => ({ x0: x, y0: y, base: pos, lock: null, track: new Track(), h: node.offsetHeight - 40 || 1, sc: scrollerIn(node, t), last: y });
  /** Let go: closes on the projection or a flick, else springs home. */
  const letGo = (d: Drag, at: number) => {
    swallowNextClick(node);
    const v = d.track.speed(at);
    const y = pos;
    if (sheetCloses(y, v, d.h)) {
      closing.add(node);
      spring(node, y, d.h + 64, Math.max(v, 0.3), (x) => {
        pos = x;
        node.style.transform = `translateY(${x}px)`;
        const s = o.scrim();
        if (s) s.style.opacity = String(Math.max(0, 1 - x / d.h));
      }, () => o.onClose(), 1, 0.3);
    } else if (y !== 0)
      spring(node, y, 0, v, write, () => {
        node.classList.remove('dragging');
        write(0);
      }, 0.8, 0.3);
    else {
      node.classList.remove('dragging');
      write(0);
    }
  };

  // The pointer path: a mouse, a pen, and pointer events sent by a page's own script. A real finger's go to touch.
  const down = (e: PointerEvent) => {
    if (e.button > 0 || !e.isPrimary || tg) return;
    const t = e.target as HTMLElement;
    if (t.closest('textarea, input')) return;
    const d = start(e.clientX, e.clientY, t);
    if (d.sc) return;
    catchIt();
    g = { ...d, id: e.pointerId, base: pos };
  };
  const move = (e: PointerEvent) => {
    if (!g || e.pointerId !== g.id) return;
    const dx = e.clientX - g.x0,
      dy = e.clientY - g.y0;
    if (!g.lock) {
      if (Math.hypot(dx, dy) < 10) return;
      g.lock = Math.abs(dy) > Math.abs(dx) ? 'y' : 'none';
      if (g.lock === 'none') return void (g = null);
      try {
        node.setPointerCapture(e.pointerId);
      } catch {
        /* not capturable */
      }
      node.classList.add('dragging');
    }
    g.track.add(e.timeStamp, dy);
    const y = g.base + dy;
    write(y < 0 ? -band(-y, g.h) : y);
  };
  const up = (e: PointerEvent) => {
    if (!g || e.pointerId !== g.id) return;
    const d = g;
    g = null;
    if (d.lock === 'y') letGo(d, e.timeStamp);
  };

  // The touch path: every real finger, the sheet's lists included.
  const finger = (e: TouchEvent) => (tg ? Array.from(e.changedTouches).find((t) => t.identifier === tg?.id) : undefined);
  const tstart = (e: TouchEvent) => {
    // The pointer path saw this finger first (pointerdown comes before touchstart); touch has it from here.
    if (g) g = null;
    if (tg || e.touches.length !== 1) return;
    const f = e.changedTouches[0];
    const t = e.target as Element;
    if (!f || t.closest?.('textarea, input')) return;
    catchIt();
    tg = { ...start(f.clientX, f.clientY, t), id: f.identifier };
  };
  const tmove = (e: TouchEvent) => {
    const f = finger(e);
    if (!tg || !f) return;
    const d = tg;
    const dx = f.clientX - d.x0,
      dy = f.clientY - d.y0;
    const downward = f.clientY > d.last;
    d.last = f.clientY;
    const atTop = !d.sc || d.sc.scrollTop <= 0;
    if (!d.lock) {
      // A first move down on a list at its top: kept from the browser at once, before its own slop starts a scroll.
      if (dy > 0 && dy >= Math.abs(dx) && atTop && e.cancelable) e.preventDefault();
      if (Math.hypot(dx, dy) < 10) return;
      if (Math.abs(dy) <= Math.abs(dx)) return void (d.lock = 'none');
      d.lock = dy > 0 && atTop ? 'y' : d.sc ? 'list' : 'y';
      if (d.lock === 'y') node.classList.add('dragging');
    }
    if (d.lock === 'none') return;
    if (d.lock === 'list') {
      // The list scrolls; once it is at its top and the finger goes on down, the sheet takes the drag from here.
      if (!(atTop && downward)) return;
      d.lock = 'y';
      d.y0 = f.clientY;
      d.base = pos;
      d.track = new Track();
      node.classList.add('dragging');
    }
    if (e.cancelable) e.preventDefault();
    let y = d.base + (f.clientY - d.y0);
    if (d.sc) {
      if (y < 0) {
        // Pushed home again: the list has the finger back.
        write(0);
        d.lock = 'list';
        node.classList.remove('dragging');
        return;
      }
      // A scroll the browser had already started does not move the list while the sheet is down.
      if (d.sc.scrollTop > 0) d.sc.scrollTop = 0;
    } else if (y < 0) y = -band(-y, d.h);
    d.track.add(e.timeStamp, f.clientY - d.y0);
    write(y);
  };
  const tend = (e: TouchEvent) => {
    const f = finger(e);
    if (!tg || !f) return;
    const d = tg;
    tg = null;
    if (d.lock === 'y' || pos !== 0) letGo(d, e.timeStamp);
  };

  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', up);
  node.addEventListener('pointercancel', up);
  node.addEventListener('touchstart', tstart, { passive: true });
  node.addEventListener('touchmove', tmove, { passive: false });
  node.addEventListener('touchend', tend);
  node.addEventListener('touchcancel', tend);
  return {
    update(next: SheetOptions) {
      o = next;
    },
    destroy() {
      release();
      stopSpring(node);
      node.removeEventListener('pointerdown', down);
      node.removeEventListener('pointermove', move);
      node.removeEventListener('pointerup', up);
      node.removeEventListener('pointercancel', up);
      node.removeEventListener('touchstart', tstart);
      node.removeEventListener('touchmove', tmove);
      node.removeEventListener('touchend', tend);
      node.removeEventListener('touchcancel', tend);
    },
  };
}
/** Sheets that left by a drag: their exit is already done, so the leaving animation does not run. */
export const closing = new WeakSet<Element>();

/** A sheet's and a scrim's exit: 240 ms, the way it came, unless a drag already took it away. */
export function leave(node: Element, { kind }: { kind: 'sheet' | 'scrim' | 'toast' }) {
  if (closing.has(node) || (kind === 'scrim' && node.nextElementSibling && closing.has(node.nextElementSibling))) return { duration: 0 };
  if (reduced()) return { duration: 150, css: (t: number) => `opacity:${t}` };
  if (kind === 'sheet') return { duration: 240, easing: (t: number) => t, css: (_t: number, u: number) => `transform:translateY(${u * 100}%)` };
  if (kind === 'toast') return { duration: 150, css: (t: number) => `opacity:${t}` };
  return { duration: 240, css: (t: number) => `opacity:${t}` };
}
/** A scrim's entrance, with its sheet's: 400 ms on the drawer curve. */
export function scrimIn(_node: Element) {
  return { duration: reduced() ? 150 : 400, css: (t: number) => `opacity:${t}` };
}

/**
 * The page's history kept in step with the pages and sheets, so the system's Back on Android goes back one step
 * (a sheet first). `depth` reads how many steps Back can take; `back` takes one. Steps taken in the page call
 * `stepped` so the history follows.
 */
export function keepHistory(depth: () => number, back: () => void) {
  let known = 0;
  let skip = 0;
  const pop = () => {
    // Round 14 (lane r14-thread): our own step back has landed; what changed meanwhile is synced now. (A sheet that
    // closed and opened another at once, More then Usage of this thread, pushed its step before the step back landed,
    // which then took it away: Back afterwards left the app.)
    if (skip > 0) return void (--skip || sync());
    known = Math.max(0, known - 1);
    if (depth() > 0) back();
  };
  window.addEventListener('popstate', pop);
  function sync() {
    if (skip > 0) return;
    const d = depth();
    while (known < d) {
      history.pushState({ lumen: known + 1 }, '');
      known++;
    }
    if (known > d) {
      // Steps taken in the page: the history goes back by as many, and the pops that follow are ours.
      const n = known - d;
      skip += 1;
      known = d;
      history.go(-n);
    }
  }
  return {
    /** Call when the depth may have changed. */
    sync,
    destroy() {
      window.removeEventListener('popstate', pop);
    },
  };
}
