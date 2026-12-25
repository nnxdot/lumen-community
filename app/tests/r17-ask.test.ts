// r17-ask (picture 27): an answer to a question or a request goes a few seconds after it was given; one that waits to
// be sent, and a failure's, stay.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ANSWER_STAYS_MS, AnswerMap } from '../src/lib/state/answers-fade.svelte';

describe('r17-ask: an answer does not linger', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());
  it('a question answered goes after a few seconds', () => {
    const m = new AnswerMap<{ kind: string; text: string; waits?: boolean }>();
    m.set('t1', { kind: 'question', text: 'Answered "Blue". Claude Code carries on.' });
    vi.advanceTimersByTime(ANSWER_STAYS_MS - 100);
    expect(m.has('t1')).toBe(true);
    vi.advanceTimersByTime(200);
    expect(m.has('t1')).toBe(false);
  });
  it('a newer answer for the same thread keeps its own time; deleting clears the timer', () => {
    const m = new AnswerMap<{ kind: string; text: string }>();
    m.set('t1', { kind: 'request', text: 'Allowed once.' });
    vi.advanceTimersByTime(ANSWER_STAYS_MS - 1_000);
    m.set('t1', { kind: 'question', text: 'Answered "Red".' });
    vi.advanceTimersByTime(2_000);
    expect(m.get('t1')?.text).toBe('Answered "Red".');
    m.delete('t1');
    expect(vi.getTimerCount()).toBe(0);
  });
  it('an answer waiting to be sent and a failure stay', () => {
    const m = new AnswerMap<{ kind: string; text: string; waits?: boolean }>();
    m.set('a', { kind: 'question', text: 'Your answer waits for Mac.', waits: true });
    m.set('b', { kind: 'failure', text: 'Trying again.' });
    vi.advanceTimersByTime(ANSWER_STAYS_MS * 3);
    expect(m.has('a') && m.has('b')).toBe(true);
    expect(vi.getTimerCount()).toBe(0);
  });
});
