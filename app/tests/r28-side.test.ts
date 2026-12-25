// Round 28, lane side (item 108, way B: Side by Side with tabs in the bar): the order of the tabs and columns as a tab
// is dragged or moved by its menu, the motion's curve, and the words. The screens are checked in checks/r28side.mjs.
import { describe, expect, it } from 'vitest';
import { moved, placed } from '../src/lib/screens/side/split-cols.svelte';
import { easeOut } from '../src/lib/screens/side/side-motion';
import { WS28 } from '../src/lib/screens/side/words-r28-side';
import { split } from '../src/lib/screens/side/split-ids.svelte';

describe('Side by Side tabs: order', () => {
  it('Move it left and right go one along, and stop at the ends', () => {
    expect(moved(['a', 'b', 'c'], 'c', -1)).toEqual(['a', 'c', 'b']);
    expect(moved(['a', 'b', 'c'], 'a', 1)).toEqual(['b', 'a', 'c']);
    const ends = ['a', 'b'];
    expect(moved(ends, 'a', -1)).toBe(ends);
    expect(moved(ends, 'b', 1)).toBe(ends);
    expect(moved(ends, 'x', 1)).toBe(ends);
  });
  it('a dragged tab goes where it is let go, and the same list comes back when nothing moved', () => {
    expect(placed(['a', 'b', 'c', 'd'], 'd', 0)).toEqual(['d', 'a', 'b', 'c']);
    expect(placed(['a', 'b', 'c', 'd'], 'a', 3)).toEqual(['b', 'c', 'd', 'a']);
    expect(placed(['a', 'b', 'c'], 'b', 9)).toEqual(['a', 'c', 'b']);
    const same = ['a', 'b', 'c'];
    expect(placed(same, 'b', 1)).toBe(same);
    expect(placed(same, 'z', 0)).toBe(same);
  });
  it('the chosen column is kept with the rest of what Side by Side shows', () => {
    expect(split).toMatchObject({ ids: [], grid: false, on: null });
  });
});

describe('Side by Side motion', () => {
  it("the curve is the app's --ease-out: starts at 0, ends at 1, fast at first", () => {
    expect(easeOut(0)).toBeCloseTo(0, 5);
    expect(easeOut(1)).toBeCloseTo(1, 5);
    expect(easeOut(0.25)).toBeGreaterThan(0.6);
    for (let t = 0; t < 1; t += 0.1) expect(easeOut(t + 0.1)).toBeGreaterThanOrEqual(easeOut(t) - 1e-9);
  });
});

describe('Side by Side words', () => {
  it('plain words: no dashes, sentence case', () => {
    const all = [WS28.tabs, WS28.tabTip, WS28.add, WS28.moveLeft, WS28.moveRight, WS28.run, WS28.more, WS28.tab('Fix the bar', 'Working')];
    for (const w of all) {
      expect(w).not.toMatch(/[—–]| - /);
      expect(w[0]).toBe(w[0].toUpperCase());
    }
    expect(WS28.tab('Fix the bar', '')).toBe('Fix the bar');
  });
});
