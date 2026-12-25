// Round 24 (lane reply, Sam's 4): when a list that follows its end (a conversation) follows it.
// - Her own scroll up, however small, stops the following: words that arrive after never pull her down. Only her own
//   scroll back down near the end, or the view truly at its end, follows again.
// - A scroll that is not hers (the list placing rows, the browser keeping a row in place) never stops it: the end it
//   was following moved, not her.
// - Her send (a message, a steer, a queued one sent now) takes the view to the end and follows (the conversation calls
//   the list's toEnd).
// Pure, so it is tested alone (tests/reply-r24.test.ts); VList.svelte keeps the state.

export interface Follow {
  /** Following the end. */
  atEnd: boolean;
  /** She scrolled up herself: only her way back down, or the very end, follows again. */
  left: boolean;
}

/** Near enough the end for her own scroll down to follow again (and for a scroll that is not hers to keep following). */
export const NEAR = 40;
/** At the end itself. */
export const AT = 2;

/**
 * The state after a scroll. `moved`: how far the view moved (negative is up). `fromEnd`: px from the end now. `hers`:
 * her own gesture (a wheel, a finger, a key, the scroll bar) came just before it. `wasEndTop`: the view stands where
 * the list last put it at the end or lower (a scroll event that came after rows grew since).
 */
export function afterScroll(f: Follow, m: { moved: number; fromEnd: number; hers: boolean; wasEndTop: boolean }): Follow {
  if (m.hers && m.moved < -0.5) return { atEnd: m.fromEnd <= AT, left: m.fromEnd > AT };
  if (m.hers && m.moved > 0.5 && m.fromEnd < NEAR) return { atEnd: true, left: false };
  if (m.fromEnd <= AT) return { atEnd: true, left: false };
  if (f.left) return { atEnd: false, left: true };
  return { atEnd: m.fromEnd < NEAR || (f.atEnd && m.wasEndTop), left: false };
}

// Round 26 (item 4, Sam: "interacting with a thread can … teleport to a spot a little higher in the page").
/** How long after her press of a key that opens or closes something its place is held (what it opened is measured,
 *  loaded or moving in that time; item 12's motion takes 160 ms). */
export const PIN_MS = 1000;

/** How far the view must move so her pressed key, now at `y` on screen, is back at `was` (none under half a pixel). */
export function pinShift(y: number, was: number): number {
  return Math.abs(y - was) > 0.5 ? y - was : 0;
}

/**
 * A pointer press alone is not a scroll of hers (round 24 counted any press in the thread as one for 0.7 s, which
 * turned off the list's holding of its place and could mark her as having left the end). It is hers only on the
 * scroll bar: a press on the scroller's own ground (`own`: not on any row), or past its content's width (`x`, `width`:
 * the press's x and the scroller's inner width). A drag counts once it moves (VList).
 */
export function barPress(m: { own: boolean; x: number; width: number }): boolean {
  return m.own || m.x >= m.width;
}

/** The kinds of row that are hers: a message of her own, one queued, one waiting in the outbox. */
export type Row = { k: string; key: string; mine?: boolean };

/**
 * She just sent something: a row of hers that was not there before (her message, a queued one, one waiting to go).
 * A message of hers counts only past every entry already seen, so older pages coming in above are never a send. The
 * first list (opening the thread) is never a send.
 */
export function sentNow(before: ReadonlySet<string> | null, rows: readonly Row[]): boolean {
  if (!before) return false;
  let last = -1;
  rows.forEach((r, i) => {
    if ((r.k === 'e' || r.k === 'rec') && before.has(r.key)) last = i;
  });
  return rows.some((r, i) => r.mine && !before.has(r.key) && (r.k !== 'e' || i > last));
}

// Round 25 (lane feel, Sam on build 15: "the page also abruptly still pushes up when i send message / steer / etc").
// Round 24's send put the view at the end in one instant jump (200 to 290 px in one frame, checks/r25feel.mjs), and
// whatever made the conversation's content shorter while it stood at its end (the message box shrinking back to one
// line after a send, a queued message leaving the list as it is sent now) had the browser pull every row down first,
// then the jump pulled them back up: the shove. Now a send glides to the end, and the place the view stands at is held.

/** How long a send's move to the end takes. */
export const GLIDE_MS = 260;
/** The farthest it glides: from farther away the view first stands this far short of the end (one frame), then glides. */
export const GLIDE_MAX = 320;

/** Where a glide to `end` starts from, standing at `top`. */
export function glideFrom(top: number, end: number): number {
  return end - top > GLIDE_MAX ? end - GLIDE_MAX : top;
}

/**
 * Where the glide stands `t` ms in: eased out from `from` toward the end, which moves as rows arrive or are measured.
 * Never back (`was`, where it stood the frame before) and never past the end.
 */
export function glideAt(from: number, end: number, t: number, was = from, ms = GLIDE_MS): number {
  if (t >= ms) return Math.max(was, end);
  const k = Math.max(0, t / ms);
  const e = 1 - (1 - k) * (1 - k);
  return Math.max(was, Math.min(end, from + (end - from) * e));
}

/**
 * Room held under the rows so the view need not move: standing at `top` in a view `view` px tall, the content (rows
 * and their room, without what is held) now ends at `content`. Past it, the browser would pull the view (and every row
 * with it) down; that much empty room is held instead, until rows fill it or it is let go.
 */
export function holdFor(top: number, content: number, view: number): number {
  return Math.max(0, Math.ceil(top + view - content));
}

// Round 27 (Sam's 60, 61 and 87): a thread at its newest stays on its foot (the message box) through a window resize,
// the box growing or shrinking as she types, a model's switch line, a card that grows, a turn that ends. Room under the
// rows (round 25's hold) is only for a send: the box shrinks back the moment she sends, before her message arrives, and
// that room is what her message glides into. Anything else that made the content shorter held empty room under the rows
// for 0.7 s or more (as long as a resize went on), the chat standing up off the box.

/** How long after her send key room may be held while her message is on its way (a remote computer's answer can take
 *  a while; the room is let go 700 ms after the last change if nothing comes). */
export const SEND_HOLD_MS = 1500;

/** Whether room may be held under the rows now: her send is under way (`sinceSend` ms since her key), its glide runs,
 *  or a fold she closed at the end keeps its room (`kept`). */
export function mayHoldRoom(m: { sinceSend: number; gliding: boolean; kept: boolean }): boolean {
  return m.gliding || m.kept || (m.sinceSend >= 0 && m.sinceSend < SEND_HOLD_MS);
}

/**
 * Her send, from a key press or a press in the page (a pointer's press, as a finger's send key sends as it lifts and
 * clears the box before its click comes, or the click): Enter (with Ctrl or Meta for a steer, never with Shift, never while
 * an input method is composing) in a message box with words in it, or a press of a send key or a queued message's
 * "Send now". `filled`: the message box has words in it; `send`: the click was on a send key or "Send now".
 */
export function isSendKey(e: { type: string; key?: string; shiftKey?: boolean; isComposing?: boolean; filled?: boolean; send?: boolean }): boolean {
  if (e.type === 'keydown') return e.key === 'Enter' && !e.shiftKey && !e.isComposing && !!e.filled;
  return (e.type === 'click' || e.type === 'pointerdown') && !!e.send;
}
