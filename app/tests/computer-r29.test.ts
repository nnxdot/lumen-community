// r29-computer (item 128): a use that has ended is in `ComputerState.done` (with `endedAt`), and its card settles under
// the reply it stood in, and only there.
import { describe, expect, it } from 'vitest';
import { check } from '../src/lib/protocol/schema';
import { COMPUTER_OBJECTS } from '../src/lib/protocol/schema-computer';
import type { ComputerLive, ComputerState } from '../src/lib/protocol/types';
import { cu, doneIn, liveIn } from '../src/lib/computer/store.svelte';

const use = (over: Partial<ComputerLive> = {}): ComputerLive => ({
  threadId: 't1',
  entryId: 'e2',
  agentId: 'antigravity',
  who: 'Antigravity',
  app: 'lumen-next.exe',
  level: 'fullAccess',
  startedAt: 1000,
  steps: [
    { text: 'Pressed h', state: 'done', at: 2000 },
    { text: 'Pressed i', state: 'done', at: 3000 },
  ],
  ...over,
});
const state = (s: Partial<ComputerState>): ComputerState => ({
  use: { on: true, never: [] },
  perms: { accessibility: 'notNeeded', screen: 'notNeeded' },
  driver: { present: true, running: false },
  ...s,
});

describe('r29 computer: the card ends with its turn', () => {
  it('the protocol takes ended uses', () => {
    expect(check(COMPUTER_OBJECTS.ComputerState, state({ done: [use({ endedAt: 84000 })] }), true)).toEqual([]);
    expect(check(COMPUTER_OBJECTS.ComputerState, state({ done: [use({ endedAt: 'soon' as unknown as number })] }), true)).not.toEqual([]);
  });

  it('the done card stands under its own reply only, and never while the thread uses an app', () => {
    cu.state = state({ done: [use({ endedAt: 84000 })] });
    expect(liveIn('t1')).toBeUndefined();
    expect(doneIn('t1', 'e2')?.endedAt).toBe(84000);
    // A later reply in the thread: no card under it.
    expect(doneIn('t1', 'e3')).toBeUndefined();
    expect(doneIn('t2', 'e2')).toBeUndefined();
    cu.state = state({ live: [use({ entryId: 'e3' })] });
    expect(liveIn('t1')?.entryId).toBe('e3');
    expect(doneIn('t1', 'e2')).toBeUndefined();
    cu.state = null;
  });
});
