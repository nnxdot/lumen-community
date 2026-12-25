// Round 15, lane phone (docs/reports/R15-PHONE.md), item 2: when a sheet let go of closes.
import { describe, expect, it } from 'vitest';
import { SHEET_FLING, sheetCloses } from '../src/lib/phone/gesture';

describe('a sheet let go of', () => {
  it('closes on a flick down of 0.5 px per ms or more, however short the drag', () => {
    expect(SHEET_FLING).toBe(0.5);
    expect(sheetCloses(30, 0.5, 900)).toBe(true);
    expect(sheetCloses(30, 2, 1000)).toBe(true);
  });
  it('closes when where it is heading is past 40% of its height', () => {
    expect(sheetCloses(400, 0, 900)).toBe(true);
    expect(sheetCloses(340, 0.3, 900)).toBe(true);
  });
  it('springs back from a slow short drag, and a flick up never closes it', () => {
    expect(sheetCloses(60, 0.1, 900)).toBe(false);
    expect(sheetCloses(30, -1, 900)).toBe(false);
  });
  it('takes 8 px or less as a tap, whatever its speed', () => {
    expect(sheetCloses(8, 3, 900)).toBe(false);
    expect(sheetCloses(5, 2, 900)).toBe(false);
  });
});
