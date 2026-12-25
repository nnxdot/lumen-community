// r18-stream: a reply's words at a steady pace (Sam: "make agent streaming a little nicer"). Agents send their text
// in bursts (a few hundred characters, then nothing for half a second). The pace draws what has arrived a few words
// at a time, at the speed the words have been arriving, and faster when it falls behind, so it is never more than
// about half a second behind what came (a quarter once the reply has ended). Each step ends at a word's end, so a
// half word never shows. It runs on animation frames only while it is behind, and draws at most every 55 ms, so a
// phone redraws the last block at most 18 times a second while words come and not at all when they don't. Under reduced
// motion or Effects: Off the owner gives each event's text at once instead.

/** The most it is behind while words come, and once the reply has ended. */
export const LAG = 500;
export const LAG_ENDED = 220;
/** The shortest gap between two draws. */
// Present short phrases together, preserving the catch-up budget on bursts.
const STEP = 55;
/** More than this behind is a flood (a thread opened on a long reply, a paste): drawn at once. */
const FLOOD = 6_000;
/** More than this in one event is a flood too (round 18, fixa): a reply that pours in faster than anyone reads, a
 *  few thousand characters every frame, never falls 6,000 behind, so without this it was paced and faded (POLISH.md
 *  73: under a flood nothing fades). An agent's burst of a few hundred characters is still paced. */
const FLOOD_EVENT = 1_500;
/** How far past the pace a step may reach to end at a word's end. */
const WORD = 24;

export class Pace {
  /** What is drawn. */
  shown: string;
  private full: string;
  /** Characters a millisecond the words have come at, smoothed. */
  private rate = 0;
  private fedAt = 0;
  private drawnAt = 0;
  private frame = 0;
  private ended = false;
  /** When the reply ended: what is left is drawn by then plus LAG_ENDED. */
  private endBy = 0;
  private carry = 0;
  /** When each length came: what came LAG ago is always drawn. */
  private came: [number, number][] = [];

  constructor(
    text: string,
    private draw: (t: string) => void,
    private now: () => number = () => performance.now(),
    private ask: (f: FrameRequestCallback) => number = (f) => requestAnimationFrame(f),
    private cancel: (n: number) => void = (n) => cancelAnimationFrame(n),
  ) {
    this.shown = text;
    this.full = text;
  }

  /** Whether words that have come are not drawn yet. */
  get behind(): boolean {
    return this.shown.length < this.full.length;
  }

  /** The text so far. `ended`: the reply has ended, so what is left is drawn sooner. */
  feed(text: string, ended = false): void {
    const t = this.now();
    if (ended && !this.ended) this.endBy = t + LAG_ENDED;
    this.ended = ended;
    if (!text.startsWith(this.shown) || text.length - this.shown.length > FLOOD || text.length - this.full.length > FLOOD_EVENT) {
      // Changed behind what is drawn (a line taken out), or too much at once: at once.
      this.full = text;
      this.set(text);
      this.stop();
      return;
    }
    if (text.length > this.full.length) {
      const dt = this.fedAt ? Math.max(16, t - this.fedAt) : LAG;
      const r = (text.length - this.full.length) / dt;
      this.rate = this.rate ? this.rate * 0.7 + r * 0.3 : r;
      this.fedAt = t;
      this.came.push([t, text.length]);
    }
    this.full = text;
    if (this.behind && !this.frame) this.frame = this.ask(this.tick);
  }

  /** Text that isn't streaming (a finished reply changed): drawn at once, the pace started again from it. */
  reset(text: string): void {
    this.stop();
    this.full = text;
    this.rate = 0;
    this.fedAt = 0;
    this.came = [];
    if (this.shown !== text) this.set(text);
  }

  /** Everything at once (the reply left the screen, or motion was turned off). */
  flush(): void {
    this.stop();
    if (this.shown !== this.full) this.set(this.full);
  }

  stop(): void {
    if (this.frame) this.cancel(this.frame);
    this.frame = 0;
  }

  private set(t: string) {
    this.shown = t;
    this.draw(t);
  }

  private tick = () => {
    this.frame = 0;
    const t = this.now();
    const dt = this.drawnAt ? t - this.drawnAt : STEP;
    if (dt < STEP && this.drawnAt) {
      this.frame = this.ask(this.tick);
      return;
    }
    const left = this.full.length - this.shown.length;
    if (left <= 0) return;
    const speed = Math.max(this.rate, this.ended ? left / Math.max(STEP, this.endBy - t) : left / LAG);
    this.carry += speed * Math.min(dt, 100);
    // What came LAG ago is drawn by now, whatever the speed says.
    let due = 0;
    while (this.came.length && this.came[0][0] <= t - LAG) due = this.came.shift()![1];
    const n = Math.max(Math.floor(this.carry), due - this.shown.length);
    if (n < 1) {
      this.frame = this.ask(this.tick);
      return;
    }
    this.carry = Math.max(0, this.carry - n);
    this.drawnAt = t;
    let end = wordEnd(this.full, this.shown.length + n);
    // The burst can stop halfway through its final word. Give the next
    // fragment two beats to finish it, without extending the lag deadline.
    if (end === this.full.length && !this.ended && due < end) {
      const tail = this.full.slice(-WORD).match(/[\p{L}\p{N}]+$/u);
      if (tail && tail[0].length < WORD && t - this.fedAt < 2 * STEP) end -= tail[0].length;
      // Keep the separator with the following phrase until the next
      // fragment arrives or the burst is due, including Markdown spaces.
      while (end > this.shown.length && /\s/.test(this.full[end - 1])) end--;
      if (end < due) end = wordEnd(this.full, due);
    }
    if (end > this.shown.length) this.set(this.full.slice(0, end));
    if (this.behind) this.frame = this.ask(this.tick);
    else this.carry = 0;
  };
}

/** The end of the word at `at` (up to WORD characters on), never inside a pair of UTF-16 halves. */
export function wordEnd(t: string, at: number): number {
  if (at >= t.length) return t.length;
  let i = at;
  const stop = Math.min(t.length, at + WORD);
  while (i < stop && !/\s/.test(t[i])) i++;
  if (i === stop && i < t.length && !/\s/.test(t[i])) i = at;
  const c = t.charCodeAt(i - 1);
  if (c >= 0xd800 && c <= 0xdbff) i++;
  return Math.min(i, t.length);
}
