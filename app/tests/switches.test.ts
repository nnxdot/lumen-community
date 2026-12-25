// Round 17 (lane compose, Sam's 14): a switch's notices as one line saying only what changed
// (src/lib/screens/thread/switches.ts).
import { describe, expect, it } from 'vitest';
import type { Entry, NoticeEntry } from '../src/lib/protocol/types';
import { foldSwitches, SAME } from '../src/lib/screens/thread/switches';

const n = (id: string, at: number, notice: NoticeEntry['notice'], o: Partial<NoticeEntry> = {}): NoticeEntry => ({ type: 'notice', id, at, notice, ...o });
const said = (id: string, at: number): Entry => ({ type: 'user', id, at, text: 'go' }) as unknown as Entry;

describe('one line per switch', () => {
  it('her picture: agent, then its model, then its effort, at once, is one agent change to model and effort', () => {
    const out = foldSwitches([
      n('a', 1000, 'agent-changed', { agentId: 'claude', fromAgentId: 'opencode', fromModel: 'haiku' }),
      n('b', 1010, 'effort-changed', { agentId: 'claude', effort: 'high' }),
      n('c', 1020, 'model-changed', { agentId: 'claude', model: 'opus' }),
    ]);
    expect(out).toEqual([{ type: 'notice', id: 'a', at: 1000, notice: 'agent-changed', agentId: 'claude', fromAgentId: 'opencode', model: 'opus', effort: 'high' }]);
  });
  it('two switches apart in time stay two lines', () => {
    const out = foldSwitches([
      n('a', 0, 'agent-changed', { agentId: 'claude', fromAgentId: 'codex' }),
      n('b', SAME + 1, 'model-changed', { agentId: 'claude', fromModel: 'opus', model: 'sonnet' }),
    ]);
    expect(out.map((e) => e.id)).toEqual(['a', 'b']);
  });
  it('a message between two switches keeps them apart', () => {
    const out = foldSwitches([n('a', 0, 'model-changed', { agentId: 'claude', fromModel: 'opus', model: 'sonnet' }), said('u', 1), n('b', 2, 'effort-changed', { agentId: 'claude', fromEffort: 'low', effort: 'high' })]);
    expect(out.map((e) => e.id)).toEqual(['a', 'u', 'b']);
  });
  it('a model change with an effort change is one model change carrying the effort', () => {
    const [one] = foldSwitches([n('a', 0, 'model-changed', { agentId: 'claude', fromModel: 'opus', model: 'sonnet' }), n('b', 5, 'effort-changed', { agentId: 'claude', fromEffort: 'max', effort: 'high' })]);
    expect(one).toMatchObject({ notice: 'model-changed', fromModel: 'opus', model: 'sonnet', effort: 'high' });
  });
  it('away and back to the same agent and model says nothing', () => {
    const out = foldSwitches([
      n('a', 0, 'agent-changed', { agentId: 'codex', fromAgentId: 'claude' }),
      n('b', 10, 'agent-changed', { agentId: 'claude', fromAgentId: 'codex' }),
    ]);
    expect(out).toEqual([]);
  });
  it('a lone notice and every other kind are left as they are', () => {
    const lone = n('a', 0, 'effort-changed', { agentId: 'claude', fromEffort: 'low', effort: 'high' });
    const other = n('b', 1, 'access-changed', { access: 'auto' });
    expect(foldSwitches([lone, other])).toEqual([lone, other]);
  });
});
