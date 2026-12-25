// Round 25, lane feel (docs/reports/R25-FEEL.md): a send's move to the end and the room held under the rows (item 3),
// and where a phone's pet stands (item 4), alone. The frames themselves are recorded by checks/r25feel.mjs.
import { describe, expect, it } from 'vitest';
import { GLIDE_MAX, GLIDE_MS, glideAt, glideFrom, holdFor } from '../src/lib/ui/follow';
import { ABOVE_H, ABOVE_W, aboveSpot } from '../src/lib/pets/clear';

describe('a send glides to the end (item 3)', () => {
  it('starts where she stands when the end is near, and GLIDE_MAX short of it when far', () => {
    expect(glideFrom(100, 300)).toBe(100);
    expect(glideFrom(100, 100 + GLIDE_MAX)).toBe(100);
    expect(glideFrom(0, 2000)).toBe(2000 - GLIDE_MAX);
    // Already past the end (rows left under her): no jump.
    expect(glideFrom(500, 400)).toBe(500);
  });
  it('eases out, never goes back, never past the end, and arrives on time', () => {
    const from = 0,
      end = 300;
    let was = from;
    const steps: number[] = [];
    for (let t = 0; t <= GLIDE_MS + 17; t += 17) {
      const at = glideAt(from, end, t, was);
      steps.push(at - was);
      expect(at).toBeGreaterThanOrEqual(was);
      expect(at).toBeLessThanOrEqual(end);
      was = at;
    }
    expect(was).toBe(end);
    // Eased out: the first frame's step is the largest, and well under the whole way (no jump).
    expect(Math.max(...steps)).toBe(steps[1]);
    expect(steps[1]).toBeLessThan(end * 0.2);
  });
  it('follows an end that moves as rows arrive, and never back when the end comes nearer', () => {
    const a = glideAt(0, 300, 100);
    const b = glideAt(0, 400, 117, a);
    expect(b).toBeGreaterThan(a);
    // The end came nearer than where it stands (rows left): it holds its place.
    expect(glideAt(0, 50, 150, a)).toBe(a);
    expect(glideAt(0, 50, GLIDE_MS, a)).toBe(a);
  });
});

describe('the room held under the rows (item 3)', () => {
  it('holds what the view would otherwise be pulled down by', () => {
    // At the end: content 900, view 500, top 400. The box shrinks back by 20: the view is 520 tall.
    expect(holdFor(400, 900, 520)).toBe(20);
    // A queued row of 99 left the list: content 801.
    expect(holdFor(400, 801, 500)).toBe(99);
    // Rows came that fill it: nothing held.
    expect(holdFor(400, 1000, 520)).toBe(0);
    expect(holdFor(400, 900, 500)).toBe(0);
  });
});

describe("a phone's pet stands above the box, over the send key (item 4)", () => {
  const box = { left: 12, top: 726, right: 378 };
  const send = { left: 333, width: 36 };
  it('is smaller than the computer’s and centred over the send key, its feet on the box’s edge', () => {
    const s = aboveSpot(box, send);
    expect([s.width, s.height]).toEqual([ABOVE_W, ABOVE_H]);
    expect(ABOVE_W).toBeLessThan(36);
    expect(s.left + s.width / 2).toBe(351);
    expect(s.top + s.height).toBe(726);
  });
  it('stays inside the box’s width, and with no key sits at its right end', () => {
    const far = aboveSpot(box, { left: 370, width: 30 });
    expect(far.left + far.width).toBeLessThanOrEqual(box.right - 6);
    const none = aboveSpot(box, null);
    expect(none.left + none.width).toBeLessThanOrEqual(box.right - 6);
    expect(none.left).toBeGreaterThan(300);
  });
  it('stands on the toolbar where it reaches under it (Phosphor’s band), not where it ends before it (the pill)', () => {
    const band = { left: 25, right: 364, top: 715 };
    const pill = { left: 25, right: 331, top: 715 };
    expect(aboveSpot(box, send, [band]).top + ABOVE_H).toBe(715);
    expect(aboveSpot(box, send, [pill]).top + ABOVE_H).toBe(726);
  });
});
