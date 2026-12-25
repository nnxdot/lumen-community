// Item 99 (her pick B): the limit line's words and what it reads from the thread (screens/cards/limit.ts).
import { describe, expect, it } from 'vitest';
import type { AgentEntry, QueuedMessage } from '../src/lib/protocol/types';
import { WLIM } from '../src/lib/computer/words-r27-computer';
import { goOnQueued, isBack } from '../src/lib/screens/cards/limit';

const M = 60_000,
  H = 60 * M;
const entry = (resetsAt?: number) => ({ type: 'agent', id: 'e1', agentId: 'devin', at: 0, text: '', state: 'failed', failureKind: 'limit', ...(resetsAt !== undefined ? { resetsAt } : {}) }) as unknown as AgentEntry;

describe('the limit line', () => {
  it('says how long until the reset, in its short form', () => {
    expect(WLIM.backIn(2 * H + 14 * M)).toBe('back in 2 h 14 m');
    expect(WLIM.backIn(2 * H)).toBe('back in 2 h');
    expect(WLIM.backIn(14 * M)).toBe('back in 14 m');
    expect(WLIM.backIn(20_000)).toBe('back in under a minute');
    expect(WLIM.backIn(3 * 24 * H + 4 * H)).toBe('back in 3 days 4 h');
    expect(WLIM.backIn(24 * H)).toBe('back in 1 day');
    expect(WLIM.limit('Devin')).toBe('Devin’s limit');
  });
  it('is back only once a known reset time has passed', () => {
    expect(isBack(entry(1000), 999)).toBe(false);
    expect(isBack(entry(1000), 1000)).toBe(true);
    expect(isBack(entry(), 10 ** 13)).toBe(false);
  });
  it('finds its own Go on in the queue, at the reset, and nothing else', () => {
    const q = (id: string, text: string, sendAt?: number): QueuedMessage => ({ id, at: 0, text, ...(sendAt !== undefined ? { sendAt } : {}) });
    const e = entry(5 * H);
    expect(goOnQueued([q('a', 'Go on'), q('b', 'Ship it', 5 * H)], e)).toBeUndefined();
    expect(goOnQueued([q('a', 'Go on', 9 * H), q('b', 'Go on', 5 * H)], e)?.id).toBe('b');
    expect(goOnQueued([q('c', 'Go on', 7 * H)], entry())?.id).toBe('c');
  });
});
