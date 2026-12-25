// Round 27 (lane lists, Sam's 96: "allow me to drag threads around in inbox and thread view"): a row dragged into her
// own order, in the Inbox, on a computer, a phone and the Fold. Loaded after the list is first drawn.
// - A mouse or a pen: pressed and moved 5 px, the row lifts (a click still opens it). A finger: held still for 320 ms
//   (a light haptic), then moved; a finger that moves first scrolls the list or swipes the row as before, and one that
//   lets go without moving gets the row's menu, as a long press does.
// - The row lifts as a raised card (65 B), the rows between make room, the place it would land shows as a slot, and the
//   list scrolls when the card is near its top or bottom. Esc puts it back. It lands only in its own zone or one that
//   can take it (inbox/order.ts): the slots of other zones aren't offered.
// - Alt+Up and Alt+Down (Option on a Mac) move the chosen row one place within its zone.
// Everything moves by transform through the motion tokens' ease (--ease-out); with reduced motion, Effects off or the
// dissolve look nothing slides: rows step into place.
// Round 28 (lane folders, Sam's 105): her folders. A folder's row lifts too (with its open threads) and lands anywhere
// in the list. A thread held over the middle of a folder's row lights it and goes in when let go; held over the middle
// of a loose thread's row, the two make a new folder (its name asked); dropped among an open folder's threads it goes
// in there; dropped in the list from a folder it comes out.
import type { App } from "../state/app.svelte";
import { grouped, listPlace, type ListItem } from "./grouping.svelte";
import type { GPlace } from "./grouping";
import { moveChange, neighbours, reorder, slotsOf, zoneFolder, type Slot } from "./order";
import { herOrder, setHerOrder } from "./order.svelte";
import { fdOf, inOf, keepsEntry, shownOrder } from "../folders/model";
import { folderEntry } from "../folders/rules";
import { ask as folderAsk, foldersOf, putIn, takeOut } from "../folders/store.svelte";

const MOUSE_SLOP = 5;
const TOUCH_SLOP = 8;
const HOLD_MS = 320;
const EDGE = 56;
const SETTLE_MS = 130;
const FOLDER_HOLD = 160;
const CREATE_HOLD = 520;

function still() {
  const d = document.documentElement;
  if (d.dataset.effects === "off" || d.dataset.lookMotion === "dissolve") return true;
  return typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
}
const can = (app: App) => ({ pin: app.has("pin"), folders: app.has("folders") });

/** The zone of a folder's row while it is dragged: it may land before or after any row of the list. */
const FOLDER_ROW = "fdrow";

/** Where a folder's row may land: before each row of the list (not inside a folder) and each other folder, and at the
 *  end. `before` and `after` are entries of her order (a thread's id, a folder's `folder_<id>`). */
export function folderSlots(items: readonly ListItem[], fid: string): Slot[] {
  const out: Slot[] = [];
  let last: string | null = null;
  items.forEach((x, i) => {
    const f = fdOf(x);
    if (f === fid || (x.t === "row" && inOf(x) === fid)) return;
    if ((x.t === "row" && inOf(x) === null) || f !== null) {
      const e = f !== null ? folderEntry(f) : x.id;
      out.push({ zone: FOLDER_ROW, at: i, before: e, after: null });
      last = e;
    }
  });
  out.push({ zone: FOLDER_ROW, at: items.length, before: null, after: last });
  return out;
}

/** Her order after `id` lands in `slot`, and what the drop changes about the thread (pinned, its folder, round 28: in
 *  or out of one of her folders). A folder's row (`fd:<id>`) moves its entry in her order. */
export async function land(app: App, place: GPlace, items: readonly ListItem[], id: string, from: string, slot: Slot) {
  const known = keepsEntry((x) => app.shells.has(x), foldersOf(app));
  if (from === FOLDER_ROW) {
    const e = folderEntry(id.slice(3));
    return setHerOrder(app, place, reorder(shownOrder(items), herOrder(app, place), e, slot.before, slot.after, known));
  }
  const ch = moveChange(from, slot.zone, app.shells.get(id), can(app));
  if (!ch) return false;
  // Among a folder's threads: its place in that folder.
  const into = zoneFolder(slot.zone);
  if (into !== null) {
    const f = foldersOf(app).find((x) => x.id === into);
    if (!f) return false;
    const at = slot.before !== null ? f.threads.indexOf(slot.before) : slot.after !== null ? f.threads.indexOf(slot.after) + 1 : 0;
    return putIn(app, into, [id], at < 0 ? undefined : at);
  }
  if (ch.into === null && !(await takeOut(app, [id]))) return false;
  const next = reorder(shownOrder(items), herOrder(app, place), id, slot.before, slot.after, known);
  const ok = await setHerOrder(app, place, next);
  if (ok && (ch.pinned !== undefined || ch.folder !== undefined) && ch.into === undefined) {
    try {
      await app.engine.threadUpdate({ id, ...ch });
    } catch (e) {
      app.fail(e);
    }
  }
  return ok;
}

/** Alt+Up or Alt+Down: the chosen row one place up or down in its zone. False where it can't go. */
export function keyMove(app: App, items: readonly ListItem[], dir: -1 | 1): boolean {
  const place = listPlace(app);
  const id = app.sel;
  if (!place || !id || app.nav === "machines") return false;
  const zones = grouped(app).zones(place, items);
  const i = items.findIndex((x) => x.t === "row" && x.id === id);
  if (i < 0 || zones[i] === null) return false;
  const n = neighbours(items, zones, id);
  const z = zones[i]!;
  if (dir < 0 && n.prev) void land(app, place, items, id, z, { zone: z, at: 0, before: n.prev, after: null });
  else if (dir > 0 && n.next) void land(app, place, items, id, z, { zone: z, at: 0, before: null, after: n.next });
  else return false;
  return true;
}

export interface DragHost {
  app: App;
  /** The list's scrolling pane, which holds its VList. */
  scroller: HTMLElement;
  /** The items as drawn. */
  items: () => readonly ListItem[];
}

type Box = { top: number; h: number; el: HTMLElement };
/** Round 28: what a thread is held over: a folder's row (it goes in) or a loose thread's row (the two make a folder). */
type Onto = { i: number; fid: string | null; tid: string | null };
/** How much of a row's middle takes a thread dropped onto it: a folder's more, a thread's less (its edges still move it). */
const ONTO_FOLDER = 0.18;
const ONTO_ROW = 0.28;

/** Lets the rows of the list in `h.scroller` be dragged. Returns what takes it away. */
export function installDrag(h: DragHost): () => void {
  const { app, scroller } = h;
  let press: { id: number; x: number; y: number; row: string; vi: HTMLElement; touch: boolean; target: Element; timer?: ReturnType<typeof setTimeout> } | null = null;
  let lift: Lift | null = null;
  let swallowUntil = 0;
  let settling = false;

  type Lift = {
    id: string;
    pid: number;
    touch: boolean;
    moved: boolean;
    place: GPlace;
    items: readonly ListItem[];
    from: string;
    s: number;
    n: number;
    h: number;
    vl: HTMLElement;
    ghost: HTMLElement;
    slotEl: HTMLElement;
    grab: number;
    y: number;
    x0: number;
    y0: number;
    slots: Slot[];
    slot: Slot | null;
    raf: number;
    target: Element;
    /** The items last seen: a list drawn again with the same rows keeps the drag; one whose rows changed ends it. */
    seen: readonly ListItem[];
    candidate?: { i: number; since: number; y: number };
    time: number;
    fraction: number;
    nav: HTMLElement | null;
    lastY?: number;
    lastScroll?: number;
    onto: Onto | null;
    ontoEl: HTMLElement | null;
  };

  const boxes = (vl: HTMLElement) => {
    const base = vl.getBoundingClientRect().top;
    const m = new Map<number, Box>();
    for (const c of vl.children) {
      const el = c as HTMLElement;
      if (el.dataset.vi === undefined) continue;
      const r = el.getBoundingClientRect();
      m.set(Number(el.dataset.vi), { top: r.top - base, h: r.height, el });
    }
    return m;
  };
  /** Where the dragged rows' top would be if they went in front of item k (the others closed up behind them). */
  const yAt = (L: Lift, b: Map<number, Box>, k: number) => {
    const at = b.get(k);
    const prev = b.get(k - 1);
    const edge = at ? at.top : prev ? prev.top + prev.h : undefined;
    return edge === undefined ? undefined : edge - (k > L.s ? L.h : 0);
  };

  /** The folder's row or loose thread's row whose middle the pointer (at `y` in the list) is over, by its place at home;
   *  never the lifted rows, a thread's own folder, or the threads inside a folder (those take it among them). */
  function ontoOf(L: Lift, b: Map<number, Box>, y: number): Onto | null {
    const mine = L.items[L.s];
    const own = mine ? inOf(mine) : null;
    for (const [i, box] of b) {
      if (i >= L.s && i < L.s + L.n) continue;
      const x = L.items[i];
      if (!x) continue;
      const f = fdOf(x);
      const loose = x.t === "row" && inOf(x) === null;
      if ((f === null || f === own) && !loose) continue;
      // Its wrapper (.vi) never moves; only what is inside makes room (inbox/grouping.css), so this is its home.
      const top = box.top;
      const band = box.h * (f !== null ? ONTO_FOLDER : ONTO_ROW);
      if (y >= top + band && y <= top + box.h - band) return { i, fid: f, tid: f === null ? x.id : null };
    }
    return null;
  }

  function begin(p: NonNullable<typeof press>, e: PointerEvent) {
    const items = h.items();
    const place = listPlace(app);
    const s = Number(p.vi.dataset.vi);
    const it = items[s];
    if (!place || app.nav === "machines" || !it || (it.t !== "row" && it.t !== "fd") || it.id !== p.row || p.vi.dataset.vk !== it.id) return;
    const zones = grouped(app).zones(place, items);
    const fid = fdOf(it);
    const from = fid !== null ? FOLDER_ROW : zones[s];
    if (from === null || from === undefined) return;
    const vl = p.vi.parentElement as HTMLElement | null;
    if (!vl) return;
    // A folder's row takes its open threads (and their helpers) with it.
    let n = items[s + 1]?.t === "kids" ? 2 : 1;
    if (fid !== null) while (s + n < items.length && (inOf(items[s + n]) === fid || (items[s + n].t === "kids" && inOf(items[s + n - 1]) === fid))) n++;
    const b = boxes(vl);
    let hh = 0;
    for (let i = s; i < s + n; i++) hh += b.get(i)?.h ?? 0;
    const top = b.get(s)?.top ?? 0;
    const sh = app.shells.get(p.row);
    const c = can(app);
    const slots = fid !== null ? folderSlots(items, fid) : slotsOf(items, zones, p.row, (z) => moveChange(from, z, sh, c) !== null);
    const ghost = document.createElement("div");
    ghost.className = "r27ghost";
    ghost.setAttribute("aria-hidden", "true");
    ghost.classList.toggle("touch", p.touch);
    for (const ch of p.vi.children) ghost.append(ch.cloneNode(true));
    ghost.style.height = `${b.get(s)?.h ?? hh}px`;
    ghost.style.transform = `translateY(${top}px)`;
    const slotEl = document.createElement("div");
    slotEl.className = "r27slot";
    slotEl.setAttribute("aria-hidden", "true");
    slotEl.style.height = `${hh}px`;
    slotEl.style.transform = `translateY(${top}px)`;
    vl.append(slotEl, ghost);
    for (let i = s; i < s + n; i++) vl.querySelector<HTMLElement>(`:scope > [data-vi="${i}"]`)?.classList.add("r27held");
    vl.classList.add("r27drag");
    if (still()) vl.classList.add("r27still");
    document.documentElement.classList.add("r27dragging");
    getSelection()?.removeAllRanges();
    requestAnimationFrame(() => ghost.classList.add("up"));
    lift = { time: performance.now(), fraction: 0,
      nav: scroller.classList.contains("plist") ? document.querySelector<HTMLElement>(".ph .tabbar") : null,
      id: p.row, pid: p.id, touch: p.touch, moved: !p.touch, place, items, from, s, n, h: hh, vl, ghost, slotEl, grab: p.y - vl.getBoundingClientRect().top - top, y: e.clientY, seen: items, x0: e.clientX, y0: e.clientY, slots, slot: null, raf: 0, target: p.target, onto: null, ontoEl: null };
    try {
      scroller.setPointerCapture(p.id);
    } catch {
      /* not capturable */
    }
    if (p.touch) {
      // A row's swipe that has not begun lets go of the finger, and the long press's own menu doesn't open now.
      p.target.dispatchEvent(new PointerEvent("pointercancel", { pointerId: p.id, bubbles: true, pointerType: "touch" }));
      document.dispatchEvent(new Event("scroll"));
      try {
        navigator.vibrate?.(8);
      } catch {
        /* no vibration */
      }
    }
    addEventListener("keydown", onKey, true);
    addEventListener("blur", cancel);
    frame();
  }

  const same = (a: readonly ListItem[], b: readonly ListItem[]) => a.length === b.length && a.every((x, i) => x.id === b[i].id);

  function cancel() {
    stopPress();
    end(false);
  }

  function frame(final = false) {
    const L = lift;
    if (!L) return;
    const now = h.items();
    if (now !== L.seen) {
      if (!same(now, L.items)) return end(false);
      L.seen = now;
    }
    // Speed in CSS pixels per second, independent of the display refresh rate.
    // The floating navigation can cover the bottom of Android's scroll area.
    const time = performance.now();
    const dt = Math.min(40, time - L.time);
    L.time = time;
    const r = scroller.getBoundingClientRect();
    const bar = L.nav?.getBoundingClientRect();
    const bottom = bar && bar.top > r.top && bar.width ? Math.min(r.bottom, bar.top) : r.bottom;
    const edge = Math.min(L.touch ? 74 : EDGE, (bottom - r.top) / 3);
    const distance = Math.min(L.y - r.top, bottom - L.y);
    if (L.moved && !final && edge > 0 && distance < edge) {
      const speed = Math.min(1, 1 - distance / edge) ** 2 * (L.touch ? 740 : 920);
      const delta = Math.sign(L.y - (bottom + r.top) / 2) * speed * dt / 1000 + L.fraction;
      L.fraction = delta - Math.trunc(delta);
      if (Math.abs(delta) >= 1) scroller.scrollTop += Math.trunc(delta);
    } else L.fraction = 0;
    if (!final) L.raf = requestAnimationFrame(() => frame());
    // A stationary pointer needs no row measurements unless the list scrolled or a hold is pending.
    if (!final && L.lastY === L.y && L.lastScroll === scroller.scrollTop && (!L.candidate || L.onto)) return;
    L.lastY = L.y;
    L.lastScroll = scroller.scrollTop;
    const vr = L.vl.getBoundingClientRect();
    const b = boxes(L.vl);
    const gy = Math.max(0, Math.min(vr.height - L.h, L.y - vr.top - L.grab));
    L.ghost.style.transform = `translateY(${gy}px)`;
    // The nearest slot it may land in; its own zone first where two are as near.
    let best: { s: Slot; y: number; d: number } | null = null;
    for (const s of L.slots) {
      const y = yAt(L, b, s.at);
      if (y === undefined) continue;
      const d = Math.abs(y - gy) - (s.zone === L.from ? 0.5 : 0);
      if (!best || d < best.d) best = { s, y, d };
    }
    const own = yAt(L, b, L.s) ?? 0;
    // Passing through a row always reorders. Pause over its center to add to an
    // existing folder or create a new one. Scrolling through rows resets the hold.
    const y = L.y - vr.top;
    const over = L.from === FOLDER_ROW || !L.moved || !app.has("folders") ? null : ontoOf(L, b, y);
    if (!over) L.candidate = undefined;
    else if (L.candidate?.i !== over.i || (!L.onto && Math.abs(L.candidate.y - y) > 5)) {
      L.candidate = { i: over.i, y, since: time };
    }
    const onto = over && L.candidate && time - L.candidate.since >= (over.fid !== null ? FOLDER_HOLD : CREATE_HOLD) ? over : null;
    if ((onto?.i ?? -1) !== (L.onto?.i ?? -1)) {
      L.ontoEl?.classList.remove("r28drop");
      L.ontoEl = onto ? L.vl.querySelector<HTMLElement>(`:scope > [data-vi="${onto.i}"]`) : null;
      L.ontoEl?.classList.add("r28drop");
      // The card thins so the row it would go into shows through it.
      L.ghost.classList.toggle("r28over", !!onto);
      if (onto) L.ghost.dataset.action = onto.fid !== null ? "Move into folder" : "Create folder";
      else delete L.ghost.dataset.action;
    }
    L.onto = onto;
    L.slot = onto ? null : (best?.s ?? null);
    const k = L.slot ? L.slot.at : L.s;
    const sy = best && !onto ? best.y : own;
    L.slotEl.style.transform = `translateY(${sy}px)`;
    L.slotEl.style.opacity = onto ? "0" : "";
    for (const [i, { el }] of b) {
      if (i >= L.s && i < L.s + L.n) {
        el.classList.add("r27held");
        continue;
      }
      el.classList.remove("r27held");
      const dy = (i > L.s ? -L.h : 0) + (i >= k ? L.h : 0);
      const shift = dy ? `${dy}px` : "";
      if (el.style.getPropertyValue("--r27y") !== shift) el.style.setProperty("--r27y", shift);
    }

  }

  function end(commit: boolean) {
    const L = lift;
    if (!L) return;
    lift = null;
    settling = true;
    removeEventListener("blur", cancel);
    cancelAnimationFrame(L.raf);
    removeEventListener("keydown", onKey, true);
    try {
      scroller.releasePointerCapture(L.pid);
    } catch {
      /* already let go */
    }
    const b = boxes(L.vl);
    const onto = commit ? L.onto : null;
    L.ontoEl?.classList.remove("r28drop");
    const home = onto ? (b.get(onto.i)?.top ?? 0) : L.slot && commit ? (yAt(L, b, L.slot.at) ?? 0) : (b.get(L.s)?.top ?? 0);
    const moved = commit && !onto && !!L.slot && L.slot.at !== L.s && L.slot.at !== L.s + L.n;
    const changes = commit && !onto && !!L.slot && L.slot.zone !== L.from;
    if (!commit) for (const c of L.vl.children) (c as HTMLElement).style?.setProperty("--r27y", "0px");
    const finish = () => {
      if (onto) dropOnto(L, onto);
      else if (moved || changes) void land(app, L.place, L.items, L.id, L.from, L.slot!);
      // The list draws her order in the same frame the lifted card goes.
      queueMicrotask(() => {
        L.vl.classList.add("r27still");
        for (const c of [...L.vl.children]) {
          const el = c as HTMLElement;
          el.classList.remove("r27held");
          el.style?.removeProperty("--r27y");
        }
        settling = false;
        L.ghost.remove();
        L.slotEl.remove();
        L.vl.classList.remove("r27drag");
        requestAnimationFrame(() => L.vl.classList.remove("r27still"));
        document.documentElement.classList.remove("r27dragging");
      });
    };
    L.slotEl.classList.add("out");
    if (still()) return finish();
    L.ghost.classList.remove("up");
    // Into a folder (or a new one): the card goes into the row it was held over, smaller, and fades.
    const to = onto ? [{ transform: `translateY(${home}px) scale(0.92)`, opacity: 0 }] : [{ transform: `translateY(${home}px)` }];
    const a = L.ghost.animate([{ transform: L.ghost.style.transform, opacity: onto ? 0.6 : 1 }, ...to], { duration: SETTLE_MS, easing: "cubic-bezier(0.23, 1, 0.32, 1)", fill: "forwards" });
    a.onfinish = finish;
    a.oncancel = finish;
  }

  /** A thread let go over a folder's row goes into it; over a loose thread's, the two make a folder, its name asked. */
  function dropOnto(L: Lift, o: Onto) {
    if (o.fid !== null) void putIn(app, o.fid, [L.id]);
    else if (o.tid) folderAsk.v = { k: "make", ids: [o.tid, L.id], at: { place: L.place, order: shownOrder(L.items) } };
  }

  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || !lift) return;
    e.preventDefault();
    e.stopPropagation();
    end(false);
  };

  const stopPress = () => {
    if (press?.timer) clearTimeout(press.timer);
    press = null;
  };

  const down = (e: PointerEvent) => {
    if (lift || settling || !e.isPrimary || (e.pointerType === "mouse" && (e.button !== 0 || e.shiftKey || e.metaKey || e.ctrlKey || e.altKey))) return;
    swallowUntil = 0;
    const t = e.target as Element | null;
    if (!t || t.closest(".qa, a[href], input, textarea, [contenteditable], .r27kids, .r27kfold, .gh:not(.r28fc), .r27ghost")) return;
    const vi = t.closest<HTMLElement>(".vi");
    const it = vi ? h.items()[Number(vi.dataset.vi)] : undefined;
    // Only a row of the list these items draw (not another list in the same pane); round 28: or a folder's row.
    if (!vi || (it?.t !== "row" && it?.t !== "fd") || vi.dataset.vk !== it.id || !listPlace(app) || app.nav === "machines") return;
    const touch = e.pointerType === "touch";
    stopPress();
    press = { id: e.pointerId, x: e.clientX, y: e.clientY, row: it.id, vi, touch, target: t };
    if (touch) {
      const p = press;
      p.timer = setTimeout(() => {
        if (press === p && p.vi.isConnected) {
          press = null;
          begin(p, new PointerEvent("pointermove", { clientX: p.x, clientY: p.y }));
        }
      }, HOLD_MS);
    }
  };
  const move = (e: PointerEvent) => {
    if (lift) {
      if (e.pointerId !== lift.pid) return;
      if (!lift.moved && Math.hypot(e.clientX - lift.x0, e.clientY - lift.y0) > TOUCH_SLOP) lift.moved = true;
      lift.y = e.clientY;
      return;
    }
    if (!press || e.pointerId !== press.id) return;
    const d = Math.hypot(e.clientX - press.x, e.clientY - press.y);
    if (press.touch) {
      if (d > TOUCH_SLOP) stopPress();
      return;
    }
    if (d > MOUSE_SLOP) {
      const p = press;
      press = null;
      begin(p, e);
      if (lift) (lift as Lift).y = e.clientY;
    }
  };
  const up = (e: PointerEvent) => {
    if (press && e.pointerId === press.id) stopPress();
    const L = lift;
    if (!L || e.pointerId !== L.pid) return;
    // Only the real finger's lifting counts: the row's swipe is let go by one made here.
    if (e.type === "pointercancel" && !e.isTrusted) return;
    swallowUntil = performance.now() + 600;
    if (e.type === "pointercancel") return end(false);
    if (L.touch && !L.moved) {
      // Held and let go without moving: the row's menu, as a long press gives it.
      end(false);
      const x = e.clientX,
        y = e.clientY,
        t = L.target;
      void import("../context/open.svelte").then((m) => {
        const el = m.placeOf(t);
        if (el && t.isConnected) m.open(t, el, x, y, true);
      });
      return;
    }
    // A quick flick can finish between animation frames.
    L.y = e.clientY;
    frame(true);
    end(true);
  };
  // A click that ends a drag neither opens the row nor what lies under it.
  const click = (e: MouseEvent) => {
    if (performance.now() < swallowUntil) {
      swallowUntil = 0;
      e.preventDefault();
      e.stopPropagation();
    }
  };
  // Once lifted, a finger moves the card, not the list (the browser would scroll it).
  const tmove = (e: TouchEvent) => {
    if (lift && e.cancelable) e.preventDefault();
  };
  // A row's picture is not the browser's to drag: the row is.
  const nodrag = (e: DragEvent) => {
    if ((e.target as Element | null)?.closest?.(".vi")) e.preventDefault();
  };
  const scrolled = () => {
    if (press?.touch) stopPress();
  };

  scroller.addEventListener("pointerdown", down);
  scroller.addEventListener("pointermove", move);
  scroller.addEventListener("pointerup", up);
  scroller.addEventListener("pointercancel", up);
  scroller.addEventListener("click", click, true);
  scroller.addEventListener("touchmove", tmove, { passive: false });
  scroller.addEventListener("scroll", scrolled, { passive: true });
  scroller.addEventListener("dragstart", nodrag);
  return () => {
    stopPress();
    end(false);
    scroller.removeEventListener("pointerdown", down);
    scroller.removeEventListener("pointermove", move);
    scroller.removeEventListener("pointerup", up);
    scroller.removeEventListener("pointercancel", up);
    scroller.removeEventListener("click", click, true);
    scroller.removeEventListener("touchmove", tmove);
    scroller.removeEventListener("scroll", scrolled);
    scroller.removeEventListener("dragstart", nodrag);
  };
}
