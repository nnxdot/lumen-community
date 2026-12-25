// Round 23, lane cardcpu (Sam: a starfield card kept Lumen busy while she only looked at it): which HTML cards run.
// A card's page runs behind a prelude of Lumen's (card-host.html, lumenPace) that holds its frames, timers and CSS
// animations when told, and paces them while it runs. One pacer for the whole window tells each card's frame:
//   { lumenCardRun: { go, share, full } }
// go: the card is seen: the window is shown, Lumen is the app in front, the card is on screen and nothing (a pop-up, a
// sheet, a page over it) covers it. share: the script time a second (ms) each running card may take: SHARED split
// between the cards that run. full: she pressed Full speed on that card, which lifts its rate and budget (not the pause)
// until the card goes (she leaves the thread). over: the pointer is over the card's frame. The frame says when the
// pointer came ({ lumenCardPace: { over: true } }, given to Hand.over); the window says when it left, by hearing the
// pointer move over itself again (a frame's own pointerout, and the window's pointerleave on the frame, don't always
// come). A message is sent only when what a card is told changes.

/** Script time a second (ms) all running cards share. */
export const SHARED = 48;

export type Seen = { inView: boolean; covered: boolean; full: boolean; over?: boolean };
export type Run = { go: boolean; share: number; full: boolean; over: boolean };

/** What each card is told, from what the window and each card are. */
export function decide(shown: boolean, front: boolean, cards: Seen[]): Run[] {
  const on = cards.map((c) => shown && front && c.inView && !c.covered);
  const n = on.filter(Boolean).length;
  const share = Math.round((SHARED / Math.max(1, n)) * 10) / 10;
  return cards.map((c, i) => ({ go: on[i], share, full: c.full, over: !!c.over && on[i] }));
}

/** Of points sampled over the part of a frame that is on screen, how many something else is on top of. */
export function coveredAt(rect: { left: number; top: number; right: number; bottom: number }, vw: number, vh: number, hit: (x: number, y: number) => boolean): boolean {
  const l = Math.max(0, rect.left), t = Math.max(0, rect.top), r = Math.min(vw, rect.right), b = Math.min(vh, rect.bottom);
  if (r - l < 4 || b - t < 4) return false;
  const pts: [number, number][] = [[0.5, 0.5], [0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]];
  let over = 0;
  for (const [fx, fy] of pts) if (!hit(l + (r - l) * fx, t + (b - t) * fy)) over++;
  // Covered when most of it is: a tooltip or a small menu over one corner leaves it running.
  return over >= 4;
}

export type Hand = { full(v: boolean): void; over(): void; now(): Run; drop(): void };
type Entry = { frame: HTMLIFrameElement; post: (m: { lumenCardRun: Run }) => void; seen: Seen; told: string; off: () => void };

class Pacer {
  private cards = new Set<Entry>();
  private io: IntersectionObserver | null = null;
  private poll: ReturnType<typeof setInterval> | null = null;
  private soon: ReturnType<typeof setTimeout> | null = null;
  private front = true;
  private off: (() => void) | null = null;

  /** The pointer is over the window's own page, so over no card. */
  private moved = () => {
    let any = false;
    for (const c of this.cards) if (c.seen.over) ((c.seen.over = false), (any = true));
    if (any) this.tell();
  };

  private shown() { return document.visibilityState !== 'hidden'; }

  /** Tells each card what changed for it. */
  private tell() {
    const list = [...this.cards];
    const runs = decide(this.shown(), this.front, list.map((c) => c.seen));
    list.forEach((c, i) => {
      const r = runs[i];
      const s = JSON.stringify(r);
      if (s === c.told) return;
      c.told = s;
      c.post({ lumenCardRun: r });
    });
    this.keepWatch();
  }

  /** Whether something is on top of each card that is on screen: checked each second while one is, and soon after a
   *  press or a key (a pop-up opens on one). */
  private look = () => {
    const vw = innerWidth, vh = innerHeight;
    for (const c of this.cards) {
      if (!c.seen.inView) { c.seen.covered = false; continue; }
      const f = c.frame;
      c.seen.covered = coveredAt(f.getBoundingClientRect(), vw, vh, (x, y) => { const e = document.elementFromPoint(x, y); return e === f; });
    }
    this.tell();
  };
  private lookSoon = () => {
    if (this.soon) clearTimeout(this.soon);
    this.soon = setTimeout(() => ((this.soon = null), this.look()), 150);
  };
  private keepWatch() {
    const need = this.shown() && this.front && [...this.cards].some((c) => c.seen.inView);
    if (need && !this.poll) this.poll = setInterval(this.look, 1000);
    else if (!need && this.poll) (clearInterval(this.poll), (this.poll = null));
  }

  private start() {
    this.io = new IntersectionObserver((es) => {
      for (const e of es) for (const c of this.cards) if (c.frame === e.target) c.seen.inView = e.isIntersecting;
      this.look();
    });
    // Lumen in front: the window has the focus, or a frame in it does (a card she clicked into).
    const focus = () => setTimeout(() => {
      const f = document.hasFocus();
      if (f !== this.front) ((this.front = f), this.look());
    }, 0);
    const vis = () => this.look();
    this.front = document.hasFocus();
    addEventListener('focus', focus);
    addEventListener('blur', focus);
    document.addEventListener('visibilitychange', vis);
    addEventListener('pointerdown', this.lookSoon, true);
    addEventListener('keydown', this.lookSoon, true);
    addEventListener('resize', this.lookSoon);
    addEventListener('pointermove', this.moved, { capture: true, passive: true });
    document.documentElement.addEventListener('pointerleave', this.moved);
    this.off = () => {
      removeEventListener('pointermove', this.moved, true);
      document.documentElement.removeEventListener('pointerleave', this.moved);
      removeEventListener('focus', focus);
      removeEventListener('blur', focus);
      document.removeEventListener('visibilitychange', vis);
      removeEventListener('pointerdown', this.lookSoon, true);
      removeEventListener('keydown', this.lookSoon, true);
      removeEventListener('resize', this.lookSoon);
    };
  }
  private stop() {
    this.io?.disconnect();
    this.io = null;
    this.off?.();
    this.off = null;
    if (this.poll) clearInterval(this.poll);
    if (this.soon) clearTimeout(this.soon);
    this.poll = this.soon = null;
  }

  add(frame: HTMLIFrameElement, post: Entry['post'], full = false): Hand {
    if (!this.cards.size) this.start();
    // Until the observer has looked, a card counts as on screen: it was just put there.
    const c: Entry = { frame, post, seen: { inView: true, covered: false, full, over: false }, told: '', off: () => {} };
    const enter = () => ((c.seen.over = true), this.tell());
    const leave = () => ((c.seen.over = false), this.tell());
    frame.addEventListener('pointerenter', enter);
    frame.addEventListener('pointerleave', leave);
    c.off = () => (frame.removeEventListener('pointerenter', enter), frame.removeEventListener('pointerleave', leave));
    this.cards.add(c);
    this.io?.observe(frame);
    // The others' shares change with one more card.
    this.tell();
    return {
      full: (v) => {
        if (c.seen.full === v) return;
        c.seen.full = v;
        this.tell();
      },
      over: () => {
        if (c.seen.over) return;
        c.seen.over = true;
        this.tell();
      },
      now: () => {
        const list = [...this.cards];
        const r = decide(this.shown(), this.front, list.map((x) => x.seen))[list.indexOf(c)];
        c.told = JSON.stringify(r);
        return r;
      },
      drop: () => {
        if (!this.cards.delete(c)) return;
        c.off();
        this.io?.unobserve(frame);
        if (!this.cards.size) this.stop();
        else this.tell();
      },
    };
  }
}

let one: Pacer | null = null;
/** The window's one pacer. */
export const pacer = () => (one ??= new Pacer());
