// Round 23, lane cardcpu: the card's prelude (card-host.html, lumenPace) on a fake clock, and the window's pacer
// (card-pace.ts): frames and timers held while a card isn't seen and picked up where they were, the rate while seen,
// the budget and its note, Full speed, the shares between cards, and what the host and the card say to each other.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { coveredAt, decide, SHARED } from '../src/lib/markdown/card-pace';

const HOST = fs.readFileSync(path.join(__dirname, '../src/lib/markdown/card-host.html'), 'utf8');
const SRC = HOST.slice(HOST.indexOf('/*pace>*/') + 9, HOST.indexOf('/*<pace*/'));

type Fn = (...a: unknown[]) => void;
/** A window on a fake clock: native frames every 1000/hz ms, timers by their due time; cost(ms) spends script time. */
function world(init?: { go?: boolean; share?: number; full?: boolean }, hz = 60) {
  let t = 0;
  let seq = 0;
  const timers = new Map<number, { due: number; fn: Fn }>();
  const frames = new Map<number, Fn>();
  const sent: unknown[] = [];
  const listeners: Record<string, Fn[]> = {};
  const styles: { parentNode: unknown; textContent: string }[] = [];
  const head = { appendChild: (s: { parentNode: unknown; textContent: string }) => ((s.parentNode = head), styles.push(s)), removeChild: (s: { parentNode: unknown }) => (s.parentNode = null) };
  const anim = { playState: 'running', paused: 0, played: 0, pause() { this.paused++; this.playState = 'paused'; }, play() { this.played++; this.playState = 'running'; } };
  const parent = { postMessage: (m: unknown) => sent.push(m) };
  let dpr = 3;
  const w: Record<string, unknown> = {
    performance: { now: () => t },
    requestAnimationFrame: (fn: Fn) => (frames.set(++seq, fn), seq),
    cancelAnimationFrame: (id: number) => frames.delete(id),
    setTimeout: (fn: Fn, d = 0) => (timers.set(++seq, { due: t + Math.max(0, d), fn }), seq),
    clearTimeout: (id: number) => timers.delete(id),
    parent,
    document: { createElement: () => ({ parentNode: null, textContent: '' }), head, getAnimations: () => [anim], querySelectorAll: () => [] },
    addEventListener: (k: string, fn: Fn) => (listeners[k] ??= []).push(fn),
  };
  Object.defineProperty(w, 'devicePixelRatio', { get: () => dpr, configurable: true });
  const pace = new Function('w', 'init', `return (${SRC})(w, init)`)(w, init) as { hold(): void; resume(): void; now(): Record<string, number | boolean> };
  const page = {
    raf: w.requestAnimationFrame as (cb: (ts: number) => void) => number,
    st: w.setTimeout as (fn: Fn, d?: number) => number,
    si: w.setInterval as (fn: Fn, d?: number) => number,
    ct: w.clearTimeout as (id: number) => void,
    now: () => (w.performance as { now(): number }).now(),
  };
  let spend = 0;
  /** The page's own work: the clock moves on while its callback runs. */
  const work = () => { t += spend; };
  /** Runs the clock to `to`, firing native frames at the display's rate and timers when due. */
  function run(ms: number) {
    const end = t + ms;
    for (let guard = 0; ; guard++) {
      if (guard > 200_000) throw new Error(`the clock is stuck at ${t}: ${timers.size} timers, ${frames.size} frames`);
      const nextFrame = frames.size ? Math.ceil((t + 0.001) / (1000 / hz)) * (1000 / hz) : Infinity;
      let nextT = Infinity;
      let nextId = -1;
      for (const [id, x] of timers) if (x.due < nextT) ((nextT = x.due), (nextId = id));
      const next = Math.min(nextFrame, nextT);
      if (next > end) break;
      t = Math.max(t, next);
      if (nextT <= nextFrame) {
        const x = timers.get(nextId)!;
        timers.delete(nextId);
        x.fn();
      } else {
        const fs_ = [...frames.values()];
        frames.clear();
        for (const f of fs_) f(t);
      }
    }
    t = end;
  }
  const tell = (run: { go?: boolean; share?: number; full?: boolean; over?: boolean }) => (listeners.message ?? []).forEach((f) => f({ source: parent, data: { lumenCardRun: run } }));
  const input = (k: string, e: Record<string, unknown> = {}) => (listeners[k] ?? []).forEach((f) => f(e));
  return {
    w, pace, page, run, tell, input, sent, styles, anim,
    work,
    get t() { return t; },
    set cost(ms: number) { spend = ms; },
    set dpr(v: number) { dpr = v; },
    native: () => ({ timers: timers.size, frames: frames.size }),
  };
}

/** A page's frame loop: counts its frames and keeps the times it was given. */
function loop(x: ReturnType<typeof world>) {
  const seen: number[] = [];
  const step = (ts: number) => { seen.push(ts); x.work(); x.page.raf(step); };
  x.page.raf(step);
  return seen;
}

describe('the prelude paces a card while it is seen', () => {
  it('holds a frame loop to about 10 a second at rest, where the display gives 60', () => {
    const x = world();
    const seen = loop(x);
    x.run(3000);
    expect(seen.length).toBeGreaterThanOrEqual(26);
    expect(seen.length).toBeLessThanOrEqual(31);
  });
  it('to about 30 a second while the pointer is over the card, and back to 10 a few seconds after it leaves', () => {
    const x = world();
    const seen = loop(x);
    x.input('pointerover');
    x.run(2000);
    const over = seen.length;
    expect(over).toBeGreaterThanOrEqual(54);
    expect(over).toBeLessThanOrEqual(61);
    x.input('pointerout', { relatedTarget: null });
    x.run(3000);
    const after = seen.length;
    x.run(2000);
    expect(seen.length - after).toBeLessThanOrEqual(21);
  });
  it('the pointer coming over the card is told to the card once, and the card\'s word that it went counts', () => {
    const x = world();
    const seen = loop(x);
    x.input('pointermove');
    x.input('pointermove');
    expect(x.sent).toEqual([{ lumenCardPace: { over: true } }]);
    x.tell({ over: true });
    x.run(1000);
    expect(seen.length).toBeGreaterThanOrEqual(27);
    x.tell({ over: false });
    x.run(4000);
    const n = seen.length;
    x.run(2000);
    expect(seen.length - n).toBeLessThanOrEqual(21);
  });
  it('a touch counts as recent for a few seconds', () => {
    const x = world();
    const seen = loop(x);
    x.input('pointerdown');
    x.run(1000);
    expect(seen.length).toBeGreaterThanOrEqual(27);
  });
  it('holds a fast interval and a timeout loop to the same rate, and leaves a slow interval and a one-off timeout alone', () => {
    const x = world();
    let fast = 0, chain = 0, slow = 0, once = 0;
    x.page.si(() => fast++, 16);
    const again = () => { chain++; x.page.st(again, 0); };
    x.page.st(again, 0);
    x.page.si(() => slow++, 500);
    x.page.st(() => once++, 5);
    x.run(2000);
    expect(fast).toBeGreaterThanOrEqual(18);
    expect(fast).toBeLessThanOrEqual(21);
    expect(chain).toBeLessThanOrEqual(22);
    expect(slow).toBe(4);
    expect(once).toBe(1);
  });
  it('full speed gives the page every display frame', () => {
    const x = world({ full: true });
    const seen = loop(x);
    x.run(1000);
    expect(seen.length).toBeGreaterThanOrEqual(58);
  });
  it('a canvas asks for at most twice the screen\'s pixels', () => {
    const x = world();
    expect(x.w.devicePixelRatio).toBe(2);
    x.dpr = 1.25;
    expect(x.w.devicePixelRatio).toBe(1.25);
  });
});

describe('the prelude holds a card that is not seen, and it picks up where it was', () => {
  it('no frame and no timer runs while held, and no native timer or frame is kept waiting', () => {
    const x = world();
    const seen = loop(x);
    let ticks = 0;
    x.page.si(() => ticks++, 200);
    x.run(1000);
    const [f0, t0] = [seen.length, ticks];
    x.tell({ go: false });
    x.run(10_000);
    expect(seen.length).toBe(f0);
    expect(ticks).toBe(t0);
    expect(x.native()).toEqual({ timers: 0, frames: 0 });
    x.tell({ go: true });
    x.run(1000);
    expect(seen.length).toBeGreaterThan(f0 + 5);
    expect(ticks).toBeGreaterThanOrEqual(t0 + 4);
  });
  it('the page\'s clock stops while held: a frame after is a frame later, not ten seconds', () => {
    const x = world();
    const seen = loop(x);
    x.run(1000);
    const before = x.page.now();
    x.tell({ go: false });
    x.run(10_000);
    expect(x.page.now()).toBe(before);
    x.tell({ go: true });
    x.run(500);
    const gaps = seen.slice(1).map((v, i) => v - seen[i]);
    expect(Math.max(...gaps)).toBeLessThan(200);
  });
  it('a timeout keeps what was left of its wait', () => {
    const x = world();
    let at = -1;
    x.page.st(() => (at = x.t), 1000);
    x.run(600);
    x.tell({ go: false });
    x.run(5000);
    expect(at).toBe(-1);
    x.tell({ go: true });
    const back = x.t;
    x.run(1000);
    expect(at - back).toBeGreaterThanOrEqual(399);
    expect(at - back).toBeLessThanOrEqual(401);
  });
  it('CSS animations and the page\'s own animations pause with it and play again after', () => {
    const x = world();
    x.tell({ go: false });
    expect(x.styles.at(-1)?.textContent).toContain('animation-play-state:paused');
    expect(x.anim.paused).toBe(1);
    x.tell({ go: true });
    expect(x.styles.at(-1)?.parentNode).toBe(null);
    expect(x.anim.played).toBe(1);
  });
  it('a card told to start held runs nothing until it is seen', () => {
    const x = world({ go: false });
    const seen = loop(x);
    x.run(2000);
    expect(seen.length).toBe(0);
    x.tell({ go: true });
    x.run(1000);
    expect(seen.length).toBeGreaterThan(5);
  });
  it('only its parent can tell it', () => {
    const x = world();
    const seen = loop(x);
    x.input('message', { source: {}, data: { lumenCardRun: { go: false } } });
    x.run(1000);
    expect(seen.length).toBeGreaterThan(5);
  });
});

describe('the budget', () => {
  it('a page over its share is slowed further and says so; Full speed lifts it', () => {
    const x = world({ share: 24 });
    const seen = loop(x);
    x.cost = 8; // 8 ms a frame: 80 ms a second at 10 frames, over 24
    x.run(4000);
    expect(x.sent).toContainEqual({ lumenCardPace: { slowed: true } });
    const n = seen.length;
    x.run(3000);
    const rate = (seen.length - n) / 3;
    expect(rate).toBeLessThanOrEqual(4);
    expect(rate).toBeGreaterThanOrEqual(2);
    x.tell({ full: true });
    expect(x.sent.at(-1)).toEqual({ lumenCardPace: { slowed: false } });
    const m = seen.length;
    x.run(1000);
    expect(seen.length - m).toBeGreaterThan(20);
  });
  it('a cheap page is never slowed', () => {
    const x = world();
    loop(x);
    x.cost = 0.5;
    x.input('pointerover');
    x.run(5000);
    expect(x.sent.filter((m) => 'slowed' in (m as { lumenCardPace: object }).lumenCardPace)).toEqual([]);
  });
  it('a slowed page that gets cheap is let back up', () => {
    const x = world({ share: 24 });
    const seen = loop(x);
    x.cost = 8;
    x.run(4000);
    x.cost = 0.2;
    x.run(8000);
    expect(x.sent.at(-1)).toEqual({ lumenCardPace: { slowed: false } });
    const n = seen.length;
    x.run(2000);
    expect(seen.length - n).toBeGreaterThanOrEqual(18);
  });
});

describe('the pacer: which cards run and their shares', () => {
  const card = (o: Partial<{ inView: boolean; covered: boolean; full: boolean }> = {}) => ({ inView: true, covered: false, full: false, ...o });
  it('a card runs only when the window is shown, Lumen is in front, it is on screen and nothing covers it', () => {
    expect(decide(true, true, [card()])[0].go).toBe(true);
    expect(decide(false, true, [card()])[0].go).toBe(false);
    expect(decide(true, false, [card()])[0].go).toBe(false);
    expect(decide(true, true, [card({ inView: false })])[0].go).toBe(false);
    expect(decide(true, true, [card({ covered: true })])[0].go).toBe(false);
  });
  it('the cards that run share the budget; one off screen takes no share', () => {
    const r = decide(true, true, [card(), card(), card({ inView: false })]);
    expect(r.map((x) => x.go)).toEqual([true, true, false]);
    expect(r[0].share).toBe(SHARED / 2);
    expect(decide(true, true, [card()])[0].share).toBe(SHARED);
    expect(decide(true, true, Array.from({ length: 6 }, () => card()))[0].share).toBe(SHARED / 6);
  });
  it('the pointer is over a card only while it runs', () => {
    expect(decide(true, true, [card({ over: true } as never), card()]).map((x) => x.over)).toEqual([true, false]);
    expect(decide(true, false, [card({ over: true } as never)])[0].over).toBe(false);
  });
  it('Full speed goes with its card', () => {
    expect(decide(true, true, [card({ full: true }), card()]).map((x) => x.full)).toEqual([true, false]);
  });
  it('a card is covered when most of what is on screen of it is under something else', () => {
    const rect = { left: 0, top: 0, right: 400, bottom: 300 };
    expect(coveredAt(rect, 1200, 750, () => true)).toBe(false);
    expect(coveredAt(rect, 1200, 750, () => false)).toBe(true);
    // A small menu over one corner: one point of five.
    expect(coveredAt(rect, 1200, 750, (x, y) => !(x < 150 && y < 100))).toBe(false);
    // Only what is on screen is sampled.
    expect(coveredAt({ left: 0, top: -1000, right: 400, bottom: 100 }, 1200, 750, (x, y) => y < 100)).toBe(false);
  });
});

describe('the host page', () => {
  it('writes the prelude before the page, with only yes, no and a number from the card', () => {
    expect(HOST).toContain("var pace = '<script>(' + lumenPace + ')(window,' + JSON.stringify(init) + ')<\\/script>';");
    expect(HOST).toContain('document.write(base + pace + d.lumenCard + tail);');
    expect(SRC).not.toMatch(/<\/script/i);
  });
});

describe('no colour literal in the files this lane touched', () => {
  const ROOT = path.join(__dirname, '../src/lib');
  const FILES = ['markdown/card-pace.ts', 'markdown/HtmlCard.svelte', 'markdown/visual-card.css', 'markdown/card-host.html'];
  const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
  const LITERALS = [/#[0-9a-fA-F]{3,8}\b(?![\w-])/, /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/, new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i')];
  const strip = (s: string) => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/(^|[^:])\/\/.*$/gm, '$1');
  // visual-card.css is older than this lane: only its new rule is read.
  const part = (f: string, s: string) => (f.endsWith('visual-card.css') ? s.slice(s.indexOf('lane cardcpu'), s.indexOf('}', s.indexOf('lane cardcpu')) + 1) : s);
  for (const f of FILES)
    it(f, () => {
      const lines = strip(part(f, fs.readFileSync(path.join(ROOT, f), 'utf8'))).split('\n');
      const bad = lines.map((l, i) => [i + 1, l] as const).filter(([, l]) => LITERALS.some((r) => r.test(l)));
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
});
