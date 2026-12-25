// Round 26, lane helpers (C6): a wake turn (a `helpers-told` notice and the reply it started) is a turn of its own for
// Undo This Turn: the key on its reply undoes it alone, and the ask counts it among the turns after hers.
import { describe, expect, it } from 'vitest';
import type { Entry } from '../src/lib/protocol/types';
import { offer } from '../src/lib/undo/undo.svelte';
import { promptOf, startsTurn } from '../src/lib/undo/key.svelte';

const u = (id: string, at: number, checkpoint?: string): Entry => ({ type: 'user', id, at, text: `said ${id}`, ...(checkpoint ? { checkpoint } : {}) });
const a = (id: string, at: number): Entry => ({ type: 'agent', id, at, agentId: 'claude', state: 'done', text: `answer ${id}`, steps: [] });
const told = (id: string, at: number, checkpoint?: string): Entry => ({ type: 'notice', id, at, notice: 'helpers-told', detail: 'Lumen told it', ...(checkpoint ? { checkpoint } : {}) });

describe('a wake turn', () => {
  const es: Entry[] = [u('u1', 1, 'c1'), a('a1', 2), told('w1', 3, 'c2'), a('a2', 4), u('u2', 5), a('a3', 6)];
  it('starts at its notice, never at her message before it', () => {
    expect(startsTurn(es[2])).toBe(true);
    expect(startsTurn({ type: 'notice', id: 'x', at: 0, notice: 'turn-undone' })).toBe(false);
    expect(promptOf(es, 'a2')?.id).toBe('w1');
    expect(promptOf(es, 'a1')?.id).toBe('u1');
    expect(promptOf(es, 'a3')?.id).toBe('u2');
  });
  it('is counted as a turn of its own, and its files go back from its own checkpoint', () => {
    expect(offer(es, es[0] as never)).toEqual({ later: 2, files: 'restored' });
    expect(offer(es, es[2] as never)).toEqual({ later: 1, files: 'restored' });
    expect(offer([...es.slice(0, 2), told('w2', 3), a('a4', 4)], told('w2', 3) as never).files).toBe('none');
  });
});
