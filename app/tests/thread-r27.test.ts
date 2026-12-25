// Round 27, lane thread (docs/reports/R27-THREAD.md): a thread at its newest stays on its foot through a resize, typing
// and a send (Sam's 60, 61, 87, 90), and the message box's references to its "@" list are always valid (D2), alone.
import { describe, expect, it } from 'vitest';
import { afterScroll, holdFor, isSendKey, mayHoldRoom, SEND_HOLD_MS } from '../src/lib/ui/follow';
import { optionId, popRefs, popShown } from '../src/lib/screens/thread/poprefs';

describe('60, 61, 87: room is held under the rows only for a send', () => {
  it('no send, no glide, no fold she closed: nothing is held (a resize, the box losing a line, a turn that ends)', () => {
    expect(mayHoldRoom({ sinceSend: Infinity, gliding: false, kept: false })).toBe(false);
  });
  it('from her send key until her message has glided in (or the time runs out)', () => {
    expect(mayHoldRoom({ sinceSend: 0, gliding: false, kept: false })).toBe(true);
    expect(mayHoldRoom({ sinceSend: SEND_HOLD_MS - 1, gliding: false, kept: false })).toBe(true);
    expect(mayHoldRoom({ sinceSend: SEND_HOLD_MS, gliding: false, kept: false })).toBe(false);
    expect(mayHoldRoom({ sinceSend: Infinity, gliding: true, kept: false })).toBe(true);
  });
  it('a fold she closed at the end keeps its room (round 26)', () => {
    expect(mayHoldRoom({ sinceSend: Infinity, gliding: false, kept: true })).toBe(true);
  });
  it('a send key is Enter without Shift in a box with words, or a press of Send or Send now', () => {
    expect(isSendKey({ type: 'keydown', key: 'Enter', filled: true })).toBe(true);
    expect(isSendKey({ type: 'keydown', key: 'Enter', filled: false })).toBe(false);
    expect(isSendKey({ type: 'keydown', key: 'Enter', shiftKey: true, filled: true })).toBe(false);
    expect(isSendKey({ type: 'keydown', key: 'Enter', isComposing: true, filled: true })).toBe(false);
    expect(isSendKey({ type: 'keydown', key: 'a', filled: true })).toBe(false);
    expect(isSendKey({ type: 'click', send: true })).toBe(true);
    expect(isSendKey({ type: 'pointerdown', send: true })).toBe(true);
    expect(isSendKey({ type: 'click', send: false })).toBe(false);
  });
  it('the browser pulling the view down to the shorter end keeps it following (no "New below")', () => {
    // A window made taller: the view moves up the content by what it grew, to the end, not by her hand.
    expect(afterScroll({ atEnd: true, left: false }, { moved: -150, fromEnd: 0, hers: false, wasEndTop: false })).toEqual({ atEnd: true, left: false });
    expect(holdFor(500, 900, 400)).toBe(0);
  });
});

describe('D2: the "@" list is named only by ids that are there', () => {
  const items = [{ key: 'f:src/a.ts' }, { key: 'f:src/b.ts' }];
  it('no list drawn, no references', () => {
    expect(popRefs('cpop-s1', null, items, 0)).toEqual({});
    expect(popRefs('cpop-s1', { kind: '@' }, [], 0)).toEqual({});
    expect(popShown({ kind: '@' }, [])).toBe(false);
  });
  it('"/" with nothing found still draws its list (it says so): the list, no row', () => {
    expect(popRefs('cpop-s1', { kind: '/' }, [], 0)).toEqual({ controls: 'cpop-s1', active: undefined });
  });
  it('the highlighted row by an id that carries its item; past the end, none', () => {
    const r = popRefs('cpop-s1', { kind: '@' }, items, 1);
    expect(r.controls).toBe('cpop-s1');
    expect(r.active).toBe(optionId('cpop-s1', 1, items[1]));
    expect(popRefs('cpop-s1', { kind: '@' }, items, 2).active).toBeUndefined();
    expect(popRefs('cpop-s1', { kind: '@' }, items, -1).active).toBeUndefined();
  });
  it('a row filled again under the same place gets another id; ids are safe and differ per box', () => {
    expect(optionId('cpop-s1', 0, { key: 'f:a' })).not.toBe(optionId('cpop-s1', 0, { key: 'f:b' }));
    expect(optionId('cpop-s1', 0, { key: 'f:a' })).not.toBe(optionId('cpop-s2', 0, { key: 'f:a' }));
    expect(optionId('cpop-s1', 3, { key: 'f:src/a b#"c.ts' })).toMatch(/^[A-Za-z0-9_-]+$/);
  });
});
