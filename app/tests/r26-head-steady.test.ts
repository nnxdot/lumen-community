// Round 26, lane head, item 48 (Sam: "devices button and view flickers while trying to reconnect to a device"): a
// device tried again shows one steady Reconnecting from its first lost try until it is back (at once) or given up.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { GIVE_UP, resetSteady, steady, wasUp } from '../src/lib/devices/steady.svelte';

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(1_000_000);
  resetSteady();
});
afterEach(() => {
  resetSteady();
  vi.useRealTimers();
});

describe('a device tried again (48)', () => {
  it('stays Reconnecting through every try, whatever each try says, and is back at once', () => {
    expect(steady('mac', true)).toBe('up');
    // The link drops; each try says connecting, then can't be reached, then a moment online, then down again.
    const tries: [boolean, boolean][] = [[false, true], [false, true], [true, false], [false, true], [false, false]];
    const shown: string[] = [];
    for (const [up, trying] of tries) {
      vi.advanceTimersByTime(3_000);
      shown.push(steady('mac', up, trying));
    }
    // A link truly up shows at once; every down try after it is the same Reconnecting.
    expect(shown).toEqual(['reconnecting', 'reconnecting', 'up', 'reconnecting', 'reconnecting']);
    expect(wasUp('mac')).toBe(true);
  });
  it('is given up after GIVE_UP from its first lost try, and only then shows offline', () => {
    steady('pc', true);
    expect(steady('pc', false, true)).toBe('reconnecting');
    vi.advanceTimersByTime(GIVE_UP - 1_000);
    expect(steady('pc', false, true)).toBe('reconnecting');
    vi.advanceTimersByTime(1_000);
    expect(steady('pc', false, true)).toBe('off');
    // Back after it was given up: at once.
    expect(steady('pc', true)).toBe('up');
  });
  it('sets one wake for when a Reconnecting runs out, so what shows it is drawn again', () => {
    steady('pc', true);
    steady('mac', true);
    expect(steady('pc', false, true)).toBe('reconnecting');
    vi.advanceTimersByTime(1_000);
    expect(steady('mac', false, true)).toBe('reconnecting');
    expect(vi.getTimerCount()).toBe(1);
    vi.advanceTimersByTime(GIVE_UP);
    expect(vi.getTimerCount()).toBe(0);
  });
  it('never invents a Reconnecting: one never up and not tried is offline, one lost long ago is given up', () => {
    expect(steady('old', false)).toBe('off');
    expect(steady('far', false, true, Date.now() - GIVE_UP - 1)).toBe('off');
    expect(steady('new', false, true, Date.now() - 1_000)).toBe('reconnecting');
    expect(wasUp('new')).toBe(false);
  });
});
