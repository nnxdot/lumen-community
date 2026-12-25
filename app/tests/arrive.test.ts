// A streaming reply's words arriving (POLISH.md 73, src/lib/markdown/arrive.ts): which runs are wrapped, and when.
import { describe, expect, it, vi } from 'vitest';
import { MdStream, type Block } from '../src/lib/markdown/parse';
import { Arrive, type Piece } from '../src/lib/markdown/arrive';

const arrs = (b: Block[]): Piece[] => {
  const last = b[b.length - 1] as { c?: Piece[] };
  const out: Piece[] = [];
  const walk = (xs: Piece[]) => xs.forEach((x) => (x.t === 'arr' ? out.push(x) : 'c' in x && walk(x.c as Piece[])));
  walk(last?.c ?? []);
  return out;
};

describe('arrive', () => {
  it('wraps only what an event added, never on the first event seen, and lets go once faded', () => {
    let t = 1000;
    vi.spyOn(performance, 'now').mockImplementation(() => t);
    const s = new MdStream(), a = new Arrive();
    expect(arrs(a.view(s.update('The sheet now '), false))).toEqual([]);
    t += 30;
    const one = arrs(a.view(s.update('The sheet now keeps to one '), false));
    expect(one.map((x) => x.t === 'arr' && x.v)).toEqual(['keeps to one ']);
    t += 30;
    const two = arrs(a.view(s.update('The sheet now keeps to one **page** of'), false));
    // The earlier run keeps its place in the fade (30 ms in); the new one starts; inside strong too.
    expect(two.map((x) => x.t === 'arr' && [x.v, x.d])).toEqual([['keeps to one ', 30], ['page', 0], [' of', 0]]);
    t += 200;
    expect(a.settle()).toBe(true);
    expect(arrs(a.view(s.update('The sheet now keeps to one **page** of'), false))).toEqual([]);
    vi.restoreAllMocks();
  });
  it("wraps nothing for a flood, under Effects: Off or reduced motion, and only the new text after a long paragraph's cut", () => {
    const s = new MdStream(), a = new Arrive();
    a.view(s.update('Start '), false);
    expect(arrs(a.view(s.update('Start ' + 'word '.repeat(200)), false))).toEqual([]);
    expect(arrs(a.view(s.update('Start ' + 'word '.repeat(201)), true))).toEqual([]);
    // A long paragraph cut while it streams: the piece after the cut is new text, and only it fades.
    const s2 = new MdStream(), a2 = new Arrive();
    const long = 'x '.repeat(2040);
    a2.view(s2.update(long), false);
    const after = a2.view(s2.update(long + 'y '.repeat(30)), false);
    expect((after[after.length - 1] as { cont?: true }).cont).toBe(true);
    expect(arrs(after).map((x) => x.t === 'arr' && x.v).join('')).toMatch(/^[y ]+$/);
  });
  it('a new block of its own fades in whole, once something was seen', () => {
    const s = new MdStream(), a = new Arrive();
    a.view(s.update('One paragraph.'), false);
    expect(arrs(a.view(s.update('One paragraph.\n\nThe next'), false)).map((x) => x.t === 'arr' && x.v)).toEqual(['The next']);
  });
});
