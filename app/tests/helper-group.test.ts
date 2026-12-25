import { describe, expect, it } from 'vitest';
import { helperGroup } from '../src/lib/inbox/helper-group';
import type { AttentionKind, RunState } from '../src/lib/protocol/types';

const row = (id: number, kind: AttentionKind, run: RunState = 'idle') => ({ id, run, attention: { kind, at: 0 } });

describe('sidebar helpers', () => {
  it('puts requests and questions before ongoing work, preserving order within states', () => {
    const group = helperGroup([row(1, 'working'), row(2, 'request', 'working'), row(3, 'working', 'working'), row(4, 'question')]);
    expect(group.visible.map(r => r.helper.id)).toEqual([2, 4, 1]);
    expect(group.counts).toEqual([{ kind: 'working', count: 2 }]);
  });

  it('counts hidden waits and keeps every helper available in large groups', () => {
    const group = helperGroup(Array.from({ length: 500 }, (_, id) => row(id, 'none', 'waiting')));
    expect(group.counts).toEqual([{ kind: 'waiting', count: 500 }]);
    expect(group.visible).toHaveLength(3);
    expect(group.all.at(-1)?.helper.id).toBe(499);
  });

  it('collapses terminal states and shows new work again', () => {
    const helpers = [row(1, 'stopped'), row(2, 'finished'), row(3, 'none', 'failed')];
    expect(helperGroup(helpers).visible).toEqual([]);
    expect(helperGroup(helpers).counts).toEqual([
      { kind: 'failure', count: 1 }, { kind: 'finished', count: 1 }, { kind: 'stopped', count: 1 },
    ]);
    expect(helperGroup([...helpers, row(4, 'working', 'working')]).visible.map(r => r.helper.id)).toEqual([4]);
  });
});
