// A streaming reply's words arriving (POLISH.md 73, reports/R5-P3.md). The stream re-reads only the last block and
// draws it afresh at every event, so the words that event added are found by comparing the last block's text with
// the text it had: the run that is new is drawn inside one element of its own (`arr`), which fades in. A run stays
// wrapped while it fades (about 150 ms); drawn again by a later event, it keeps its place in the fade by a negative
// delay; after that it is plain text again. So the page holds at most the runs of the last 150 ms, never one element
// per word, and nothing is wrapped when the thread is opened, scrolled to or a reply arrives whole.
import type { Block, Inline, Item } from './parse';

/** A run of text that arrived `d` ms ago (drawn with that much of its fade already done). */
export type Arr = { t: 'arr'; v: string; d: number; k: string; code?: true };
export type Piece = Inline | Arr;

/** How long a run fades in, and the most characters one event may add and still fade (more is a flood: at once). */
const FADE = 150;
const CAP = 600;

type Run = { s: number; e: number; at: number };
type Kids = { c: Piece[] };

function flat(items: readonly Inline[]): string {
  let o = '';
  for (const x of items) o += x.t === 'text' || x.t === 'code' || x.t === 'path' ? x.v : x.t === 'br' ? '\n' : 'c' in x ? flat(x.c) : '';
  return o;
}
const flatItem = (it: Item): string => flat(it.c) + (it.sub ? '\n' + it.sub.items.map(flatItem).join('\n') : '');
const blockText = (b: Block): string | null => ('c' in b ? flat(b.c) : b.t === 'ul' || b.t === 'ol' ? b.items.map(flatItem).join('\n') : null);

export class Arrive {
  private prev: string | null = null;
  private runs: Run[] = [];
  /** When the last block was last drawn afresh: its runs' delays are counted from then, so drawing it again for a
   *  settle (in place, keyed by where each run starts) leaves the fades that go on as they are. */
  private drawn = 0;

  /** The blocks to draw: the last one with its new runs wrapped. Called at every event while the reply streams. */
  view(blocks: Block[], still: boolean): Block[] {
    if (still) {
      this.prev = null;
      this.runs = [];
      return blocks;
    }
    const last = blocks[blocks.length - 1];
    const text = last ? blockText(last) : null;
    const now = performance.now();
    if (text === null) {
      this.prev = text;
      this.runs = [];
      return blocks;
    }
    if (this.prev === null || !text.startsWith(this.prev)) {
      // The first event seen here (opened, scrolled to), or a block of its own begun (a long paragraph's next piece
      // too: it is cut at the first space past its length, so what follows the cut always just arrived): it fades only
      // after one was seen.
      const fresh = this.prev !== null && text.length <= CAP;
      this.runs = fresh && text ? [{ s: 0, e: text.length, at: now }] : [];
    } else if (text.length > this.prev.length) {
      this.runs = this.runs.filter((r) => now - r.at < FADE);
      if (text.length - this.prev.length <= CAP) this.runs.push({ s: this.prev.length, e: text.length, at: now });
      else this.runs = [];
    }
    if (text !== this.prev) this.drawn = now;
    this.prev = text;
    return this.runs.length ? [...blocks.slice(0, -1), this.wrap(last, this.drawn)] : blocks;
  }

  /** At a run's end: forget the runs that have faded. True if one was forgotten (draw again, plain). */
  settle(): boolean {
    const now = performance.now();
    const n = this.runs.length;
    this.runs = this.runs.filter((r) => now - r.at < FADE - 10);
    return this.runs.length < n;
  }

  private wrap(b: Block, now: number): Block {
    let at = 0;
    const cut = (items: readonly Inline[]): Piece[] => {
      const out: Piece[] = [];
      for (const x of items) {
        if (x.t === 'text') {
          let from = 0;
          for (const r of this.runs) {
            const s = Math.max(r.s - at, from),
              e = Math.min(r.e - at, x.v.length);
            if (e <= s) continue;
            if (s > from) out.push({ t: 'text', v: x.v.slice(from, s) });
            out.push({ t: 'arr', v: x.v.slice(s, e), d: Math.round(now - r.at), k: 'a' + (at + s) });
            from = e;
          }
          if (from < x.v.length) out.push(from ? { t: 'text', v: x.v.slice(from) } : x);
          at += x.v.length;
        } else if (x.t === 'code') {
          const r = this.runs.find((r) => at >= r.s && at < r.e);
          out.push(r ? { t: 'arr', v: x.v, d: Math.round(now - r.at), k: 'a' + at, code: true } : x);
          at += x.v.length;
        } else if (x.t === 'br') {
          out.push(x);
          at += 1;
        } else if (x.t === 'path') {
          // Round 16: a path is drawn whole (a link once it is known to be there), never faded in pieces.
          out.push(x);
          at += x.v.length;
        } else if ('c' in x) out.push({ ...x, c: cut(x.c) } as Inline & Kids);
        else out.push(x);
      }
      return out;
    };
    // In the order blockText reads them: an item's words, then the list inside it, one character between each.
    const items = (list: Item[]): Item[] =>
      list.map((it) => {
        const c = cut(it.c) as Inline[];
        at += 1;
        return it.sub ? { ...it, c, sub: { ...it.sub, items: items(it.sub.items) } } : { ...it, c };
      });
    if ('c' in b) return { ...b, c: cut(b.c) as Inline[] };
    if (b.t === 'ul' || b.t === 'ol') return { ...b, items: items(b.items) };
    return b;
  }
}
