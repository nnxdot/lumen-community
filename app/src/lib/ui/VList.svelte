<script lang="ts" module>
  export interface VListApi {
    reveal(index: number): void;
    restoreRow(key: string, top: number, start: boolean): boolean;
    toEnd(): void;
    /** Round 25: to the end in one short eased move (instant under reduced motion), then following. */
    glideEnd(respectScroll?: boolean): void;
    /** Round 27 (Sam's 87): something in the message box just changed (a key, a paste): a list at its end is put back
     *  at its end before the frame is drawn. */
    stay(): void;
    /** Round 27 (Sam's 60, 61, 87): she is sending (Enter, the send key, a queued message sent now). Only from then
     *  until her message has glided in may room be held under the rows (the box shrinking back as it sends). */
    sending(live?: boolean): void;
  }
</script>

<script lang="ts" generics="T">
  // A windowed list: only rows near the screen exist in the page. Heights are estimated, then measured as rows
  // appear, and the offsets after a changed row are worked out again once per frame. It scrolls inside a scroller
  // it is given, so several lists and other content can share one scrolling pane.
  import { onMount, untrack, type Snippet } from 'svelte';
  import { loadMotion, motion } from '../state/motion.svelte';
  import { FOLD_MS } from '../screens/steps/fold';
  import { afterScroll, AT, barPress, glideAt, glideFrom, GLIDE_MAX, GLIDE_MS, holdFor, mayHoldRoom, NEAR, pinShift, PIN_MS, SEND_HOLD_MS } from './follow';

  let {
    items,
    key,
    estimate,
    scroller,
    row,
    overscan = 500,
    follow = false,
    api = $bindable(),
    label,
    role,
    anchor = false,
    leadingKey,
    selected = null,
    slide,
    card = '',
    onfollow,
  }: {
    items: readonly T[];
    key: (item: T, index: number) => string;
    estimate: (item: T) => number;
    scroller: HTMLElement | undefined;
    row: Snippet<[T, number]>;
    overscan?: number;
    /** Keep the end in view while it grows, when the person is already at the end. */
    follow?: boolean;
    api?: VListApi;
    label?: string;
    role?: string;
    /** Keep the row at the top of the view where it is when rows are put in front of it or above it change height
     *  (a conversation paging in older entries). */
    anchor?: boolean;
    /** The paging button stays at the top of the list. Anchor the first message instead. */
    leadingKey?: string;
    /** The key of the selected row (POLISH.md 76): when it changes and `slide()` says the change may move (a pointer's,
     *  with motion on), one card behind the rows slides from the old row to the new one, then the row's own lift
     *  takes over. Where either row is not drawn, or for a key, the lift simply moves. */
    selected?: string | null;
    slide?: () => boolean;
    /** The element inside a row that carries the selected lift (`.ir`, `.pr`). */
    card?: string;
    /** Round 24 (lane reply): told when a list that follows its end stops or starts following it (she scrolled up
     *  herself; she came back, or her send took it there). */
    onfollow?: (following: boolean) => void;
  } = $props();

  let el: HTMLDivElement | undefined = $state();
  const heights = new Map<string, number>();
  let offsets = $state.raw<Float64Array>(new Float64Array(1));
  let scrollTop = $state(0);
  let viewH = $state(0);
  let top0 = $state(0);
  let dirtyFrom = Infinity;
  let raf = 0;
  let atEnd = true;
  /** Round 24 (lane reply, Sam's 4): she scrolled up herself, so words that arrive never pull her down; only her own
   *  way back near the end, the very end, or her send (toEnd) follows again (ui/follow.ts). */
  let left = false;
  /** When her own gesture (a wheel, a finger, a scrolling key, the scroll bar) last came, and whether a finger is on. */
  let hersAt = -Infinity;
  let touching = false;
  let lastTop = 0;
  /** Where toEnd last put the view: a scroll event that arrives after it, when rows have grown since, is not the
   *  person leaving the end. */
  let endTop = -1;
  /** Round 25 (lane feel): empty room held under the rows while the view follows its end, where the content got
   *  shorter under it (the message box shrank back, a queued row left): the view and every row stay where they are
   *  until rows fill it, rather than the browser pulling them all down. Let go gently if nothing comes. */
  let hold = $state(0);
  let holdT: ReturnType<typeof setTimeout> | undefined;
  let holdRaf = 0;
  /** A send's glide to the end is under way. */
  let gliding = false;
  let glideRaf = 0;
  /** Rows were added after the end (not older ones in front) since the list last placed them, and the list has been
   *  taken to its end once (so a thread opening never glides). */
  let arrived = false;
  let wentEnd = false;
  /** Round 27 (Sam's 60: "Resizing this window moves the thread chat up"; 61: "sending a message sent the chat up";
   *  87: "when im typing the chat glitches"). Round 25 held room under the rows whenever the content got shorter under
   *  a view at its end, for any reason: a window made taller or wider (rows wrap shorter), the box losing a line as she
   *  types or deletes, a turn's working line going. The rows stood where they were over empty room, then slid down
   *  700 ms after the last change, and a change that kept coming (a resize being dragged) kept them up: her picture's
   *  empty thread. Now room is held only for a send (from her key until her message has glided in, ui/follow.ts
   *  `mayHoldRoom`), and for a fold she closed (`kept`); otherwise a thread at its newest stays on its foot, the box. */
  let sendAt = -Infinity;
  const holding = () => mayHoldRoom({ sinceSend: performance.now() - sendAt, gliding, kept });
  /** Round 26 (item 4, fix 2): a key she pressed that opens or closes something in a row (a step group, a thought, an
   *  edit's change, "Show earlier steps": `[aria-expanded]` or `[data-hold]`) stays where it is on screen while what it
   *  opened is measured and moves; the list does not follow its end for that change. Round 24 sent the view to the new
   *  end, so the key jumped up by what opened (33 px in one frame, NOTES.md "Item 4", 4b). `y`: its top on screen when
   *  pressed; `dy`: its top within its row (the row stands in for it if the key is swapped out). */
  let pinned: { node: Element; row: Element | null; y: number; dy: number; h: number; short: boolean; changed: boolean; until: number } | null = null;
  let foldTimer: ReturnType<typeof setTimeout> | undefined;
  // A live send can temporarily remove both the draft and the optimistic row.
  // Give the browser room before it can clamp scrollTop, then measure the actual
  // rows synchronously when the replacement is in place.
  let reserveTimer: ReturnType<typeof setTimeout> | undefined;
  let reserved: HTMLElement | null = null;
  let reading = false;
  let phone: HTMLElement | null = null;
  // A keyboard can disappear between two frames. While reading above the end, keep
  // enough room for the current offset even at the larger viewport size. Leave a
  // few pixels of travel so a resize cannot masquerade as scrolling to the end.
  function reserve(top: number) {
    if (!el?.parentElement || el.parentElement.parentElement !== scroller) return;
    reserved = el.parentElement;
    reserved.style.justifyContent = 'flex-start';
    reserved.style.minHeight = `calc(100% + ${top + (reading ? AT + 1 : 0)}px)`;
  }
  function releaseReserve() {
    reading = false;
    clearTimeout(reserveTimer);
    reserveTimer = undefined;
    if (reserved) {
      reserved.style.removeProperty('min-height');
      reserved.style.removeProperty('justify-content');
      reserved = null;
    }
  }
  let kept = false;
  /** A thread shorter than its view sits on its foot (styles/r10-thread.css), so what opens under her key would push
   *  the rows above it up: the list's bottom margin moves it instead (negative: its rows go past the foot and the
   *  thread scrolls to them; positive: temporary room under the rows for what closed). */
  let sink = 0;
  let sinkTotal = 0;
  function setSink(v: number) {
    sink = Math.round(v * 10) / 10;
    sinkTotal = totalNow();
    if (el) el.style.marginBottom = sink ? `${sink}px` : '';
  }
  let told = true;
  function tell() {
    const f = follow && atEnd;
    if (f !== told) {
      told = f;
      onfollow?.(f);
    }
  }
  /** A list inside another windowed list moves with it, so its place is read again on scroll. */
  let nested = false;

  function rebuild(from = 0) {
    const n = items.length;
    let o = offsets;
    if (o.length !== n + 1) {
      const next = new Float64Array(n + 1);
      next.set(o.subarray(0, Math.min(o.length, n + 1)));
      o = next;
      from = Math.min(from, Math.max(0, Math.min(offsets.length, n + 1) - 1));
    } else o = o.slice();
    for (let i = Math.max(0, from); i < n; i++) {
      const it = items[i];
      o[i + 1] = o[i] + (heights.get(key(it, i)) ?? estimate(it));
    }
    offsets = o;
  }

  // At the very top a new page puts an estimated row above the first real message.
  // Keep the message as our reference through measurement until the reader moves.
  type RowPin = { i: number; k: string; dy: number; n: number };
  let pagePin: (RowPin & { top: number }) | null = null;

  // New or reordered items: everything after the first change is placed again.
  let prev: readonly T[] = [];
  // Compute the new offsets before the DOM patch. Otherwise a changed
  // length briefly gives a tall list height zero and mounts its first rows.
  $effect.pre(() => {
    void items;
    untrack(() => {
      const a = pin(prev);
      pagePin = null;
      const grew = wentEnd && prev.length > 0 && items.length > prev.length && key(items[0], 0) === key(prev[0], 0);
      // Another list (another thread) or the first one: nothing to hold until something is sent or arrives.
      if (!prev.length || !items.length || key(items[0], 0) !== key(prev[0], 0)) {
        releaseReserve();
        sendAt = -Infinity;
        pinned = null;
        if (sink) setSink(0);
      }
      rebuild(0);
      prev = items;
      if (grew) arrived = true;
      if (a) unpin(a);
      // Rows added while the view follows the end: once they are drawn, the view goes to the end, even when they
      // landed past the window and so are never measured.
      else if (follow && atEnd) later(items.length);
    });
  });

  /** The first row in view, by key, and how far the view's top is into it. */
  function pin(list: readonly T[]): RowPin | null {
    if (!anchor || !scroller || !list.length || (follow && atEnd) || offsets.length !== list.length + 1) return null;
    if (pagePin) {
      if (scroller.scrollTop === pagePin.top && list.length === pagePin.n && key(list[pagePin.i], pagePin.i) === pagePin.k) return pagePin;
      pagePin = null;
    }
    const y = scroller.scrollTop - top0;
    const skip = leadingKey !== undefined && key(list[0], 0) === leadingKey;
    if (y <= 0 && !skip) return null;
    let lo = skip ? 1 : 0,
      hi = list.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (offsets[mid + 1] <= y) lo = mid + 1;
      else hi = mid;
    }
    if (lo >= list.length) return null;
    return { i: lo, k: key(list[lo], lo), dy: y - offsets[lo], n: list.length };
  }
  /** Back to the same row after the offsets moved. */
  function unpin(a: RowPin) {
    if (!scroller) return;
    const g = a.i + items.length - a.n;
    let j = g >= 0 && g < items.length && key(items[g], g) === a.k ? g : -1;
    if (j < 0) for (let x = 0; x < items.length; x++) if (key(items[x], x) === a.k) {
      j = x;
      break;
    }
    if (j < 0) return;
    const y = top0 + offsets[j] + a.dy;
    if (Math.abs(y - scroller.scrollTop) < 0.5) return;
    if (el) el.style.height = `${offsets[items.length]}px`;
    scroller.scrollTop = y;
    scrollTop = scroller.scrollTop;
    if (a.dy < 0 && leadingKey !== undefined) pagePin = { ...a, i: j, n: items.length, top: scrollTop };
  }

  function later(from: number, now = false) {
    dirtyFrom = Math.min(dirtyFrom, from);
    if (now) {
      cancelAnimationFrame(raf);
      raf = 0;
      return place();
    }
    if (raf) return;
    raf = requestAnimationFrame(place);
  }
  function place() {
    raf = 0;
    const f = dirtyFrom;
    dirtyFrom = Infinity;
    const wasEnd = follow && atEnd;
    const a = pin(items);
    rebuild(f);
    if (a && f <= a.i) unpin(a);
    const came = arrived;
    arrived = false;
    if (holdPinned()) return;
    if (wasEnd) queueMicrotask(() => keep(came));
  }
  /** Her pressed key back where it was on screen, after what it opened or closed changed the rows' heights. True while
   *  a press is being held (the end is not followed for it). */
  function holdPinned(): boolean {
    const p = pinned;
    if (!p || !scroller || !el) return false;
    const node = p.node.isConnected ? p.node : p.row?.isConnected ? p.row : null;
    if (!node || performance.now() > p.until) {
      pinned = null;
      return false;
    }
    // Only once her press changed its row (a menu that opens over the page changes nothing here: the list goes on
    // following as before).
    if (!p.changed) {
      if (!p.row?.isConnected || p.row.getBoundingClientRect().height === p.h) return false;
      p.changed = true;
      // Keep the control steady through the fold, then retire only its spare space.
      // A quiet stream may never deliver another resize to release it. A new press,
      // scroll or send replaces the pin and owns the position instead.
      if (follow && p.node.getAttribute('aria-expanded') === 'false') {
        clearTimeout(foldTimer);
        foldTimer = setTimeout(() => {
          if (pinned !== p) return;
          pinned = null;
          if (!atEnd || (!hold && sink <= 0)) return;
          kept = false;
          letGo();
        }, reduced() ? 0 : FOLD_MS);
      }
      if (hold > 0) {
        kept = true;
        clearTimeout(holdT);
      }
    }
    if (el.style.height !== `${totalNow() + hold}px`) el.style.height = `${totalNow() + hold}px`;
    // Measured and put right a few times: each way of moving the view moves the key by what it says only in its own
    // case (a thread taller than its view scrolls; one shorter than it sits on its foot, room above it).
    for (let i = 0; i < 5; i++) {
      const d = -pinShift(node.getBoundingClientRect().top + (node === p.node ? 0 : p.dy), p.y);
      if (!d) break;
      const free = el.parentElement ? el.getBoundingClientRect().top - el.parentElement.getBoundingClientRect().top : 0;
      if (d > 0) {
        // The key went up (what opened grew under it): the view goes back up, or, at the top of a thread that sits on
        // its foot, the rows go down past the foot (the thread scrolls to them) rather than the rows above going up.
        if (scroller.scrollTop > 0.5) scroller.scrollTop = Math.max(0, scroller.scrollTop - d);
        else if (p.short || sink < 0 || free > 0.5) setSink(sink - d);
        else break;
        continue;
      }
      // The key went down (what closed shrank under it).
      if (sink < 0) setSink(Math.min(0, sink - d));
      else if (scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop > 0.5) scroller.scrollTop += Math.min(-d, scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop);
      else if (free > 0.5) setSink(sink - d);
      else {
        // At the end of a thread taller than its view: room is held under the rows (through the fold).
        kept = true;
        setHold(hold - d);
      }
    }
    // What opened fills the room held under the rows: only what the view still needs to stand where it is stays.
    if (hold > 0) {
      const need = holdFor(scroller.scrollTop, scroller.scrollHeight - hold, scroller.clientHeight);
      if (need < hold) setHold(need);
    }
    scrollTop = scroller.scrollTop;
    endTop = lastTop = scroller.scrollTop;
    // What opened reaches past the view: she reads it; words that come below never pull her away (as her own scroll
    // up would). Closed at the end (room held), she is still at the end.
    if (follow) {
      atEnd = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight <= AT;
      left = !atEnd;
    }
    anchoring();
    tell();
    return true;
  }

  const reduced = () => (typeof document !== 'undefined' && document.documentElement.dataset.effects === 'off') || typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  const totalNow = () => (offsets.length === items.length + 1 ? offsets[items.length] : 0);
  function setHold(h: number) {
    if (!el) return;
    hold = h;
    el.style.height = `${totalNow() + h}px`;
    clearTimeout(holdT);
    if (!h) kept = false;
    if (h > 0 && !kept) holdT = setTimeout(letGo, 700);
  }
  /** Hold just enough room for the view to stand at `top`. Rows just arrived can be drawn taller than their estimate
   *  before they are measured, and overflow the list's own height; the room is then measured against the real extent. */
  function holdTo(top: number, measured?: number) {
    if (!scroller || !el) return;
    const height = `${totalNow()}px`;
    if (el.style.height !== height) el.style.height = height;
    const viewport = scroller.clientHeight;
    let need = holdFor(top, measured ?? scroller.scrollHeight, viewport);
    let h = need;
    for (let i = 0; i < 3 && need > 0; i++) {
      el.style.height = `${totalNow() + h}px`;
      need = holdFor(top, scroller.scrollHeight, viewport);
      h += need;
    }
    if (h !== hold || h) setHold(h);
  }
  /** Nothing filled the held room: let it go over a short ease (the rows settle back onto the box). */
  function letGo() {
    if ((!hold && sink <= 0) || !scroller) return;
    const margin = Math.max(0, sink);
    const h0 = hold,
      t0 = performance.now();
    cancelAnimationFrame(holdRaf);
    const step = () => {
      holdRaf = 0;
      if (!scroller || (!hold && sink <= 0)) return;
      const k = reduced() ? 1 : Math.min(1, (performance.now() - t0) / 200);
      const remaining = (1 - k) ** 2;
      // Short threads use a bottom margin. Streaming text can consume part of
      // either spacer between frames, so never put that space back.
      if (margin && sink > 0) setSink(Math.min(sink, margin * remaining));
      const h = Math.min(hold, Math.round(h0 * remaining));
      hold = h;
      if (el) el.style.height = `${totalNow() + h}px`;
      lastTop = endTop = scroller.scrollTop;
      if (h > 0 || (margin && sink > 0)) holdRaf = requestAnimationFrame(step);
    };
    step();
  }
  /** The list follows its end and something under the view changed size (rows, the box, its room): the end comes into
   *  view as before, unless the content got shorter, when the place is held (`hold`). While a glide runs, it moves the
   *  view; only the room is set. */
  function keep(came = false) {
    if (pinned && !gliding && holdPinned()) return;
    if (!scroller || !el || !follow || !atEnd) return;
    // Room left under the rows of a thread on its foot for what she closed: rows that come fill it, nothing moves.
    if (sink > 0) {
      const g = totalNow() - sinkTotal;
      if (g > 0.5) setSink(Math.max(0, sink - g));
      else if (g < -0.5) sinkTotal = totalNow();
    }
    if (holding()) holdTo(lastTop);
    // Room that is being let go (letGo, after a send) goes its own gentle way; any other goes at once.
    else if (hold && !kept && !holdRaf) setHold(0);
    const need = hold;
    // Round 27 (61, a phone): the box shrank back while the glide runs (her message came first): the browser pulled
    // the view down the content; it stands where the glide put it, in this frame, not the next.
    if (gliding) {
      if (scroller.scrollTop < lastTop - 0.5) {
        scroller.scrollTop = lastTop;
        scrollTop = scroller.scrollTop;
      }
      return;
    }
    // A row that arrived (the reply's next part, a notice) is followed by the same short move as a send when it is more
    // than a line or two; words that stream into the reply move it by what came, as before.
    // Round 26 (item 4): from a line on (24 px; it was 48), so a row that comes as a turn ends (its notice) glides in.
    if (came && !need && scroller.scrollHeight - scroller.clientHeight - lastTop > 24 && !reduced()) return glide();
    scroller.scrollTop = need > 0 ? lastTop : scroller.scrollHeight;
    left = false;
    scrollTop = endTop = lastTop = scroller.scrollTop;
    anchoring();
    tell();
  }
  function stopGlide() {
    gliding = false;
    cancelAnimationFrame(glideRaf);
    glideRaf = 0;
  }
  /** One short eased move to the end, aimed again each frame at where the end now is (rows arrive and are measured as
   *  it goes); from far away it first stands GLIDE_MAX short of it. Her own gesture stops it. */
  function glide() {
    if (!scroller || !el) return;
    // The waiting row can disappear a frame before its replacement. Keep
    // the send's minimum height through that gap and the glide, including
    // when rendering a batch of history delays the next animation frame.
    if (reading || !holding() || !atEnd) releaseReserve();
    pinned = null;
    kept = false;
    // The send this glide brings in (a send that comes while it runs is the next glide's).
    const sent = sendAt;
    if (reduced()) {
      // Allow the optimistic and confirmed rows to swap even without motion.
      // End the reservation on the same schedule as a normal send.
      if (atEnd && !left && reserved && !reading) {
        clearTimeout(reserveTimer);
        reserveTimer = setTimeout(() => {
          if (reading || sendAt !== sent) return;
          sendAt = -Infinity;
          releaseReserve();
          keep();
        }, GLIDE_MS);
        keep();
        return;
      }
      sendAt = -Infinity;
      return api?.toEnd();
    }
    stopGlide();
    // The previous send may still be releasing temporary space. Only one frame
    // loop should own the height while the next message is measured.
    cancelAnimationFrame(holdRaf);
    holdRaf = 0;
    clearTimeout(holdT);
    // Following the end, the view starts where it last stood: the box shrinking back in the same moment may already
    // have had the browser pull it up the content (every row down), which the room held under the rows undoes.
    const stood = follow && atEnd ? Math.max(lastTop, scroller.scrollTop) : scroller.scrollTop;
    atEnd = true;
    left = false;
    anchoring();
    tell();
    // Measure without the spacer once per frame. holdTo restores it after computing the new position.
    const extent = () => {
      const height = `${totalNow()}px`;
      if (el!.style.height !== height) el!.style.height = height;
      return scroller!.scrollHeight;
    };
    // A short conversation is held in place with a margin instead of scrollTop.
    // Release that offset too, including when the fold has stopped changing size.
    const margin = sink;
    const initial = extent();
    const from = glideFrom(stood, initial - scroller.clientHeight);
    holdTo(from, initial);
    scroller.scrollTop = from;
    endTop = lastTop = scroller.scrollTop;
    const t0 = performance.now();
    let was = from;
    gliding = true;
    const step = () => {
      glideRaf = 0;
      if (!gliding || !scroller) return;
      const t = performance.now() - t0;
      if (margin) setSink(margin * Math.max(0, 1 - t / GLIDE_MS) ** 2);
      // Measure the real end on the final frame. Otherwise the send's minimum
      // height hides the gap from holdTo until the 1.5 s fallback fires.
      // holdTo converts leftover space to the normal easing spacer in this frame.
      if (t >= GLIDE_MS && sendAt === sent && reserved && !reading) releaseReserve();
      const measured = extent();
      const e = measured - scroller.clientHeight;
      const at = glideAt(from, e, t, was);
      // The room under the rows is what the place needs (none once the rows reach past it).
      holdTo(at, measured);
      scroller.scrollTop = at;
      was = at;
      endTop = lastTop = scroller.scrollTop;
      if (t >= GLIDE_MS) {
        gliding = false;
        // Her message is in: the send is over, and room still held under the rows goes (gently, letGo).
        if (sendAt === sent) sendAt = -Infinity;
        if (hold > 0 && !kept && !holding()) {
          clearTimeout(holdT);
          letGo();
        }
        keep();
        return;
      }
      glideRaf = requestAnimationFrame(step);
    };
    glideRaf = requestAnimationFrame(step);
  }

  function measureTop() {
    if (!el || !scroller) return;
    top0 = el.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
  }
  function onScroll() {
    if (!scroller) return;
    if (nested) measureTop();
    if (pinned?.changed && holdPinned()) return;
    scrollTop = scroller.scrollTop;
    // A scroll event comes a frame after the scroll: toEnd's own can arrive when rows have grown since, which leaves
    // the view short of the new end without the person moving it. It stays followed unless she moved it up herself.
    const top = scroller.scrollTop;
    const f = afterScroll(
      { atEnd, left },
      { moved: top - lastTop, fromEnd: scroller.scrollHeight - top - scroller.clientHeight, hers: touching || performance.now() - hersAt < 700, wasEndTop: endTop >= 0 && top >= endTop - 1 },
    );
    // Round 25: the browser pulled the view up the content (every row down) because the content got shorter under a
    // view that follows its end (the box shrank back after a send, a queued row left): the scroll event comes before
    // the frame is painted, so the place is held here and the rows never move.
    // The same when the box's height was measured (it is set to auto for a moment as it grows) or rows arrived before
    // the scroll event came: any small move up the content that is not hers is put back.
    // Round 25 (lane fix): only where the move left the view at (or within a line of) the content's end, which is what
    // the browser's own pull looks like. A scroll that took the view up the content on purpose (a request's card
    // brought into view, a diff's head, a link inside a message, a screen reader, a test's scrollIntoView) stands
    // farther from the end, and was being put back within a frame (checks/hit and a11y could never reach the steps key
    // of a working thread on a phone, under the bar).
    const fromEndNow = scroller.scrollHeight - top - scroller.clientHeight;
    // Round 27: outside a send no room is held: the view goes back to the end instead (the message box measured as it
    // grows after a promise, past VList stay()).
    if (follow && atEnd && !f.left && !gliding && top < lastTop - 0.5 && (performance.now() - sendAt < SEND_HOLD_MS || (lastTop - top <= 240 && fromEndNow <= NEAR)) && !(touching || performance.now() - hersAt < 700) && el) {
      if (holding()) {
        holdTo(lastTop);
        scroller.scrollTop = lastTop;
      } else {
        if (hold && !kept && !holdRaf) setHold(0);
        scroller.scrollTop = hold ? lastTop : scroller.scrollHeight;
      }
      scrollTop = scroller.scrollTop;
      endTop = lastTop = scroller.scrollTop;
      anchoring();
      tell();
      return;
    }
    lastTop = top;
    atEnd = f.atEnd;
    left = f.left;
    if (!atEnd) {
      stopGlide();
      if (hold) setHold(0);
    }
    anchoring();
    tell();
  }
  /** Round 18 (steady): while a list that follows its end is at its end, it keeps the place itself and the browser's
   *  own scroll anchoring is off. Left on, a visual above the view that changed height (a placeholder turning into its
   *  card) had the browser move the view to keep a node in view still, which left a thread just opened short of its
   *  end (73 px on a phone after a restart), and the scroll that followed read as her having left the end. Scrolled
   *  up, the browser's anchoring keeps her place as before. */
  function anchoring() {
    if (!follow || !scroller) return;
    if (left && (reading || phone?.dataset.kb === 'open')) {
      reading = true;
      reserve(scroller.scrollTop);
    } else if (reading) releaseReserve();
    const want = atEnd || (reserved && !reading) ? 'none' : '';
    if (scroller.style.overflowAnchor !== want) scroller.style.overflowAnchor = want;
  }

  $effect(() => {
    const s = scroller;
    if (!s) return;
    phone = follow && s.matches('.conv') ? s.closest<HTMLElement>('.ph') : null;
    s.addEventListener('scroll', onScroll, { passive: true });
    // Her own gestures, told apart from the list's own scrolls (round 24).
    const mark = () => {
      if (!reading) releaseReserve();
      pagePin = null;
      hersAt = performance.now();
      // Her own hand takes over from a glide at once, and lets go of room kept for a fold she closed.
      if (gliding) stopGlide();
      pinned = null;
      if ((kept && hold) || sink > 0) {
        kept = false;
        letGo();
      }
    };
    const keys = (e: KeyboardEvent) => {
      // Tab too (round 25): a message reached by Tab is brought into view by the browser, which is her move. Not Space
      // or Enter on a key in a row (round 26): that presses the key.
      if (e.key === ' ' && (e.target as Element | null)?.closest?.('button, [role="button"], input, textarea')) return;
      if (['ArrowUp', 'ArrowDown', 'PageUp', 'PageDown', 'Home', 'End', ' ', 'Tab'].includes(e.key)) mark();
    };
    // A tap on a step or the transcript (including dismissing the keyboard)
    // must not cancel an anchor or give browser layout changes fling momentum.
    let startY: number | undefined;
    const down = (e: TouchEvent) => {
      startY = e.touches[0]?.clientY;
    };
    const move = (e: TouchEvent) => {
      if (touching || startY === undefined || e.touches.length !== 1 || Math.abs(e.touches[0].clientY - startY) <= 6) return;
      touching = true;
      mark();
    };
    const up = () => {
      startY = undefined;
      if (!touching) return;
      touching = false;
      // A finger's fling goes on a while after it lifts.
      hersAt = performance.now() + 600;
    };
    // Round 26 (item 4, fix 4): a pointer press alone is not her scroll. The scroll bar is (ui/follow.ts barPress), and
    // so is a press that drags (a selection that scrolls the view); a touch is a finger (touchstart above).
    let pressAt: [number, number] | null = null;
    let barHeld = false;
    const pdown = (e: PointerEvent) => {
      if (e.pointerType === 'touch') return;
      if (barPress({ own: e.target === s, x: e.offsetX, width: s.clientWidth })) {
        barHeld = touching = true;
        mark();
      } else pressAt = [e.clientX, e.clientY];
    };
    const pmove = (e: PointerEvent) => {
      if (pressAt && e.buttons && Math.hypot(e.clientX - pressAt[0], e.clientY - pressAt[1]) > 6) {
        pressAt = null;
        barHeld = touching = true;
        mark();
      }
    };
    const pup = () => {
      pressAt = null;
      if (barHeld) {
        barHeld = touching = false;
        hersAt = performance.now();
      }
    };
    // A press on a key that opens or closes something in a row: its place is held while what it opened moves.
    const press = (e: MouseEvent) => {
      const t = (e.target as Element | null)?.closest?.('[aria-expanded], [data-hold]');
      // An expanding editor needs to bring its input into view instead of pinning its toggle.
      if (!t || !el?.contains(t)) return;
      if (t.hasAttribute('data-reveal-editor') && t.getAttribute('aria-expanded') === 'false') {
        pinned = null;
        return;
      }
      const row = t.closest('.vi');
      if (!row) return;
      const y = t.getBoundingClientRect().top;
      const r = row.getBoundingClientRect();
      const short = !!el.parentElement && el.getBoundingClientRect().top - el.parentElement.getBoundingClientRect().top > 0.5;
      pinned = { node: t, row, y, dy: y - r.top, h: r.height, short, changed: false, until: performance.now() + PIN_MS };
      if (gliding) stopGlide();
      // Room still held under the rows (a turn that ended) is not let go under her press: the let-go slid her key down
      // with every row and the hold then put it back up in one frame (checks/r26thread 4.2, 216 to 225 px). It waits
      // where it stands for the press; a press that changes nothing in its row lets it go after, as before.
      if ((hold > 0 && !kept) || sink > 0) {
        cancelAnimationFrame(holdRaf);
        holdRaf = 0;
        clearTimeout(holdT);
        holdT = setTimeout(letGo, PIN_MS);
      }
    };
    s.addEventListener('wheel', mark, { passive: true });
    s.addEventListener('touchstart', down, { passive: true });
    s.addEventListener('touchmove', move, { passive: true });
    s.addEventListener('touchend', up, { passive: true });
    s.addEventListener('touchcancel', up, { passive: true });
    s.addEventListener('pointerdown', pdown, { passive: true });
    window.addEventListener('pointermove', pmove, { passive: true });
    window.addEventListener('pointerup', pup, { passive: true });
    window.addEventListener('pointercancel', pup, { passive: true });
    s.addEventListener('click', press, true);
    s.addEventListener('keydown', keys);
    lastTop = s.scrollTop;
    const ro = new ResizeObserver(() => {
      // A list that was at its end stays there when its view changes size (a phone's keyboard opening shrinks it):
      // the newest line stays in view above the composer.
      const wasEnd = follow && atEnd;
      viewH = s.clientHeight;
      const oldTop = top0;
      measureTop();
      if (holdPinned()) return;
      if (!wasEnd && pagePin && oldTop !== top0 && s.scrollTop === pagePin.top) unpin(pagePin);
      if (wasEnd) keep();
    });
    ro.observe(s);
    // Round 27 (Sam's 60): the window's own resize comes before the frame is laid out, so a list at its end is put at
    // its new end in that same frame (left to the ResizeObserver, a window made smaller drew one frame short of the end,
    // the newest row under the box by what the window lost).
    const winResize = () => {
      if (follow && atEnd && !pinned) keep();
    };
    window.addEventListener('resize', winResize);
    // Round 25: the room under the rows (a phone's conversation leaves the box's height under its last row) is the
    // content's too: when it shrinks at the end, the place is held as for rows.
    const inner = s.firstElementChild;
    if (follow && inner && inner !== el) ro.observe(inner, { box: 'border-box' });
    viewH = s.clientHeight;
    nested = !!el?.parentElement?.closest('.vi');
    measureTop();
    // Initial positioning can read reactive row heights and spacers. Their changes
    // must not tear down the listeners and cancel the pending fold release.
    untrack(onScroll);
    return () => {
      s.removeEventListener('scroll', onScroll);
      s.removeEventListener('wheel', mark);
      s.removeEventListener('touchstart', down);
      s.removeEventListener('touchmove', move);
      s.removeEventListener('touchend', up);
      s.removeEventListener('touchcancel', up);
      s.removeEventListener('pointerdown', pdown);
      window.removeEventListener('pointermove', pmove);
      window.removeEventListener('pointerup', pup);
      window.removeEventListener('pointercancel', pup);
      s.removeEventListener('click', press, true);
      s.removeEventListener('keydown', keys);
      window.removeEventListener('resize', winResize);
      ro.disconnect();
      releaseReserve();
      stopGlide();
      clearTimeout(foldTimer);
      clearTimeout(holdT);
      cancelAnimationFrame(holdRaf);
    };
  });

  /** Index of the first row whose bottom is past y. */
  function find(y: number) {
    let lo = 0,
      hi = items.length;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (offsets[mid + 1] <= y) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }

  const range = $derived.by(() => {
    const n = items.length;
    if (!n || offsets.length !== n + 1) return [0, Math.min(n, 30)] as const;
    // The end row can sit beyond even the overscan of a tall reply.
    if (follow && !wentEnd && !scrollTop && !viewH) {
      return [find(Math.max(0, offsets[n] - overscan)), n] as const;
    }
    const y0 = scrollTop - top0 - overscan;
    const y1 = scrollTop - top0 + viewH + overscan;
    // From the top, the first row whatever its height (round 10: a row that is 0 px until its piece loads, first now
    // that a computer's conversation has no head row above it, was otherwise never drawn and so never grew).
    const a = y0 <= 0 ? 0 : find(y0);
    let b = find(Math.max(0, y1)) + 1;
    b = Math.min(n, Math.max(b, a + 1));
    return [a, b] as const;
  });
  const total = $derived(offsets.length === items.length + 1 ? offsets[items.length] : 0);
  const shown = $derived(items.slice(range[0], range[1]).map((it, j) => ({ it, i: range[0] + j })));

  // Rows report their height when it changes.
  const ro = typeof ResizeObserver !== 'undefined' ? new ResizeObserver((es) => {
    let from = Infinity;
    for (const e of es) {
      const t = e.target as HTMLElement;
      const k = t.dataset.vk!;
      const i = Number(t.dataset.vi);
      const h = (e.borderBoxSize?.[0]?.blockSize ?? t.getBoundingClientRect().height);
      if (heights.get(k) !== h) {
        heights.set(k, h);
        from = Math.min(from, i);
      }
    }
    // Round 18 (lane open): rows measured are placed before the frame is painted (a ResizeObserver's callback comes
    // after layout and before paint, and what it changes is drawn in the same frame). Waiting for the next frame drew
    // a thread just opened, for one frame, at the estimated offsets and at its top before it went to its end.
    if (from < Infinity) later(from, true);
  }) : null;

  function measure(node: HTMLElement) {
    ro?.observe(node);
    return { destroy: () => ro?.unobserve(node) };
  }

  api = {
    restoreRow(k: string, top: number, start: boolean) {
      if (!scroller || !el || offsets.length !== items.length + 1) return false;
      const i = items.findIndex((it, j) => key(it, j) === k);
      if (i < 0) return false;
      measureTop();
      wentEnd = true;
      atEnd = false;
      left = true;
      // Use the same pin as history paging while the newly mounted rows
      // acquire their actual heights at this width.
      if (start && i === 0) {
        // The phone and desktop have different top padding. At the start
        // preserve the start, even while the list is shorter than its view.
        scroller.scrollTop = 0;
      } else {
        const place = { i, k, n: items.length, dy: -top };
        unpin(place);
        pagePin = { ...place, top: scroller.scrollTop };
      }
      scrollTop = lastTop = scroller.scrollTop;
      anchoring();
      tell();
      return true;
    },
    reveal(index: number) {
      if (!scroller || index < 0 || index >= items.length) return;
      stopGlide();
      measureTop();
      const a = top0 + offsets[index],
        b = top0 + offsets[index + 1];
      const st = scroller.scrollTop,
        h = scroller.clientHeight;
      if (a < st) scroller.scrollTop = a;
      else if (b > st + h) scroller.scrollTop = b - h;
      atEnd = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight < 40;
      // Taken to a row on purpose (a search): the words that come after don't take her away from it.
      left = !atEnd;
      lastTop = scroller.scrollTop;
      anchoring();
      tell();
    },
    toEnd() {
      releaseReserve();
      if (!scroller) return;
      stopGlide();
      pinned = null;
      kept = false;
      if (sink) setSink(0);
      if (hold) setHold(0);
      wentEnd = true;
      scroller.scrollTop = scroller.scrollHeight;
      atEnd = true;
      left = false;
      // The desktop and Fold layouts remount this list at the breakpoint.
      // Publish the new range before paint, without waiting for a scroll event.
      scrollTop = endTop = lastTop = scroller.scrollTop;
      anchoring();
      tell();
    },
    glideEnd(respectScroll = false) {
      // During a live reply, queueing or steering shouldn't pull a reader out of older messages.
      if (respectScroll && (left || !atEnd || pinned?.changed)) return;
      glide();
    },
    sending(live = false) {
      sendAt = performance.now();
      if (!scroller || !el) return;
      // Reserve the current offset before the textarea shrinks. A scroll
      // event can arrive before the resize observer, especially on a long list.
      if (follow && atEnd && !left && !pinned && scroller.scrollTop > 0 && !reading) {
        reserve(scroller.scrollTop);
        clearTimeout(reserveTimer);
        // Fallback for a send with no incoming row (cancelled or failed).
        reserveTimer = setTimeout(() => {
          if (reading) return;
          releaseReserve();
          keep();
        }, SEND_HOLD_MS);
      }
      if (!live) return;
      // A send is not a gesture away from the end. Pinning a row here would
      // treat the queued message growing below it as a deliberate scroll up.
      // Leave the normal send glide and streaming follow in charge at the end.
      // A layout shift can leave the view just above the end without a user
      // scroll. Resume only within one glide, never after a deliberate scroll.
      if (follow && !left && (atEnd || (!pinned?.changed && scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop <= GLIDE_MAX))) {
        pinned = null;
        if (!atEnd) glide();
        return;
      }
      // While reading above, keep a visible row anchored
      // through the optimistic row, its replacement, and the composer shrinking back.
      const top = scroller.getBoundingClientRect().top;
      const row = Array.from(el.querySelectorAll(':scope > .vi')).find(v => v.getBoundingClientRect().bottom > top);
      if (!row) return;
      stopGlide();
      cancelAnimationFrame(holdRaf);
      holdRaf = 0;
      clearTimeout(holdT);
      if (hold) kept = true;
      const r = row.getBoundingClientRect();
      const short = scroller.scrollHeight <= scroller.clientHeight;
      if (!short && !reading && el.parentElement?.parentElement === scroller) {
        clearTimeout(reserveTimer);
        // 100% follows this pane's height, including a keyboard or draft resize.
        // Reserve only enough to keep its current offset valid, with no phantom new rows.
        reserve(scroller.scrollTop);
        reserveTimer = setTimeout(() => {
          if (reading) return;
          releaseReserve();
          holdPinned();
        }, 350);
      }
      pinned = { node: row, row, y: r.top, dy: 0, h: r.height, short, changed: true, until: sendAt + SEND_HOLD_MS };
      anchoring();
    },
    // Round 27 (Sam's 87, "when im typing the chat glitches"): the message box grows by setting its height to auto,
    // reading it, then setting it (Composer.svelte grow(), on every key). In between, the box is two lines tall for a
    // forced layout, the thread's view is taller, and the browser pulls the view down the content to the shorter end.
    // The box then takes its height back, the view is short again, but where it stands stays pulled: each key left the
    // thread the box's extra lines short of its end (20 px a line, up to 98 px measured), and the scroll event that
    // followed read as the thread having left its end. Called right after (a microtask), before the frame is drawn.
    stay() {
      if (follow && atEnd && !left && !pinned && !gliding) keep();
    },
  };

  // 76: one element for the whole list, moved by transform alone (and stretched to the new row's height by scale);
  // shown only while it moves, so at rest the selected row draws its own lift as before. Its code is motion/lift.ts.
  let lift: HTMLDivElement | undefined = $state();
  let selWas: string | null | undefined;
  const liftCode = $derived(motion.lift);
  // If it is not here yet, the list's first pointer press fetches it, before the click that moves the selection.
  function wantLift() {
    if (card && !motion.lift) void loadMotion();
  }
  $effect(() => {
    const k = selected;
    untrack(() => {
      const was = selWas;
      selWas = k;
      if (was === undefined || !was || !k || was === k || !card || !el || !lift || !liftCode || !slide?.()) return;
      liftCode.slide(el, lift, card, was, k);
    });
  });

  onMount(() => () => {
    cancelAnimationFrame(raf);
    ro?.disconnect();
    liftCode?.stop(lift);
  });
</script>

<div class="vl" bind:this={el} style:height="{total + hold}px" aria-label={label} {role} onpointerdown={card && !liftCode ? wantLift : undefined}>
  {#if card}<div class="vlift" bind:this={lift} aria-hidden="true"></div>{/if}
  {#each shown as s (key(s.it, s.i))}
    <div class="vi" data-vk={key(s.it, s.i)} data-vi={s.i} style:transform="translateY({offsets[s.i]}px)" use:measure>
      {@render row(s.it, s.i)}
    </div>
  {/each}
</div>
