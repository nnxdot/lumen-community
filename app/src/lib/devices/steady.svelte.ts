// Round 26 (lane head, item 48; Sam: "devices button and view flickers while trying to reconnect to a device"). What a
// device or a computer of the set shows while it is tried again. The engine says every try as it goes (a link down
// is "connecting", a failed try "can't be reached" with its reason, a link that came up and dropped "online" for a
// moment, set/link.rs), and the views drew each one: the devices key's mark came and went, a row moved between
// Online and Offline, a card's pill went amber and red in turn and its reason line came and went. Now one steady
// state is shown from the first lost try: Reconnecting, in the place and at the height it had, until it is back
// (shown at once, never held) or given up after GIVE_UP (then it is offline, or can't be reached with its reason).
// A device that was never seen up this session and is not being tried is plainly offline.

/** How long a device is shown as Reconnecting before it is given up: the engine's first five tries (1, 2, 4, 8 and
 *  16 s apart, set/link.rs) and a little more. */
export const GIVE_UP = 45_000;

export type Steady = 'up' | 'reconnecting' | 'off';

/** When each one was first lost (by its id), and the ones seen up this session. Not state: what is shown is. */
const lost = new Map<string, number>();
const seenUp = new Set<string>();
/** Moves on when a Reconnecting runs out, so what shows it is drawn again. */
const clock = $state({ n: 0 });
let timer: ReturnType<typeof setTimeout> | null = null;
let due = Infinity;
function wakeAt(at: number) {
  if (at >= due) return;
  if (timer) clearTimeout(timer);
  due = at;
  timer = setTimeout(
    () => {
      timer = null;
      due = Infinity;
      clock.n++;
    },
    Math.max(0, at - Date.now()) + 50,
  );
}

/**
 * The state to show for `id`: `up` while the engine says it is up; `trying` while the engine says it is trying it
 * (a set member's link connecting or can't be reached), with `since`, when it says it was first lost.
 */
export function steady(id: string, up: boolean, trying = false, since?: number): Steady {
  void clock.n;
  const now = Date.now();
  if (up) {
    lost.delete(id);
    seenUp.add(id);
    return 'up';
  }
  if (!seenUp.has(id) && !trying && !lost.has(id)) return 'off';
  let t = lost.get(id);
  if (t === undefined) {
    t = since !== undefined && since < now ? since : now;
    lost.set(id, t);
  }
  const end = t + GIVE_UP;
  if (end <= now) return 'off';
  wakeAt(end);
  return 'reconnecting';
}

/** Seen up this session: a device tried again says Reconnecting; one never up yet says Connecting. */
export const wasUp = (id: string) => seenUp.has(id);

/** For tests: forget everything. */
export function resetSteady() {
  lost.clear();
  seenUp.clear();
  if (timer) clearTimeout(timer);
  timer = null;
  due = Infinity;
}
