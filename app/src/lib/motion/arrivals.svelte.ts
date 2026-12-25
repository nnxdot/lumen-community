// Rows that arrive in a list while it is on screen (POLISH.md 74), for the Inbox and Threads lists on a computer, a
// phone and a Fold. A row that comes in (a thread starts needing you, a new thread appears) fades and rises in, and
// the rows below move down to make room; a row that leaves (marked done by a click) closes its gap the same way. The
// rows move by `transform` only: each row of a windowed list already stands at its offset by a transform, so the
// list eases `transform` while it changes (styles/usage.css, `.moving`), and only rows that are drawn move.
//
// Nothing moves on opening or switching a list, for a change a key caused (J, K, E, a row's actions by key), for more
// than three rows at once, under reduced motion or under Effects: Off (`data-effects="off"` on the root; absent is
// Calm). A row that moved up or down past others is drawn arriving where it now is, rather than sliding over them.
// Loaded just after a list is first drawn (the first change after that is the first that can move).

import { motionOff } from './lift';
export { motionOff };

/** The keys that are in both lists but stand in another order: those not in the longest run kept in order. */
export function movedKeys(before: readonly string[], after: readonly string[]): string[] {
  const at = new Map(before.map((k, i) => [k, i]));
  const seq = after.filter((k) => at.has(k));
  // The longest increasing run of old places, by patience sorting; what is outside it moved.
  const tails: number[] = [];
  const prevOf = new Int32Array(seq.length);
  const idx: number[] = [];
  for (let i = 0; i < seq.length; i++) {
    const v = at.get(seq[i])!;
    let lo = 0,
      hi = tails.length;
    while (lo < hi) {
      const m = (lo + hi) >> 1;
      if (tails[m] < v) lo = m + 1;
      else hi = m;
    }
    tails[lo] = v;
    idx[lo] = i;
    prevOf[i] = lo > 0 ? idx[lo - 1] : -1;
  }
  const keep = new Set<number>();
  for (let i = tails.length ? idx[tails.length - 1] : -1; i >= 0; i = prevOf[i]) keep.add(i);
  return seq.filter((_, i) => !keep.has(i));
}

export class Arrivals {
  /** The rows drawn arriving now. */
  arriving = $state.raw(new Set<string>());
  /** The list's rows move to their new places. */
  moving = $state(false);
  private known: readonly string[] = [];
  private list = '';
  private t: ReturnType<typeof setTimeout> | undefined;
  /** `lastKey`: when a key was last pressed (performance.now()), as the app keeps it. */
  constructor(private app: { lastKey: number }) {}

  /** The rows a list shows now, by key, and which list it is (a change of list never moves). */
  see(list: string, keys: readonly string[]) {
    const was = this.known;
    this.known = keys;
    if (list !== this.list) {
      this.list = list;
      return;
    }
    // The same rows in the same order (a row's own field changed, J read the next one): nothing to work out.
    if (was === keys || (was.length === keys.length && was.every((k, i) => k === keys[i]))) return;
    const before = new Set(was),
      now = new Set(keys);
    const added = keys.filter((k) => !before.has(k));
    let gone = 0;
    for (const k of was) if (!now.has(k)) gone++;
    // A change that may not move also stops one still moving, so its rows land at once.
    if (added.length + gone > 3) return this.still();
    const moved = movedKeys(was, keys);
    const n = added.length + gone + moved.length;
    if (!n) return;
    if (n > 3 || performance.now() - this.app.lastKey < 600 || motionOff() || document.hidden) return this.still();
    this.arriving = new Set([...added, ...moved]);
    this.hold(320);
  }

  /** The rows move for a while without a row arriving (a phone's answered row going to Changed). */
  hold(ms: number) {
    this.moving = true;
    clearTimeout(this.t);
    this.t = setTimeout(() => {
      this.arriving = new Set();
      this.moving = false;
    }, ms);
  }

  /** Nothing moves from now. */
  still() {
    clearTimeout(this.t);
    if (this.moving) this.moving = false;
    if (this.arriving.size) this.arriving = new Set();
  }

  stop() {
    clearTimeout(this.t);
  }
}
