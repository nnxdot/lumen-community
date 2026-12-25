import { describe, expect, it } from 'vitest';
import type { Agent, Usage } from '../src/lib/protocol/types';
import type { App, NewThread } from '../src/lib/state/app.svelte';
import { depleted, draftFast, fastForSend, fastModel } from '../src/lib/screens/compose/fast';
import { clearAttempt, resetAttempt } from '../src/lib/screens/compose/reset';
import { hasUsage, inUsage } from '../src/lib/usage';
import { u1 } from '../src/lib/usage-u1';

describe('Fast and reset tickets', () => {
  const account = { id: 'codex', installed: true, name: 'Codex' };
  const usage: Usage = { agentId: account.id, readable: true, windows: [], resetTickets: {count: 2, revision: 'one'} };

  it('keeps earned tickets visible without any named window, even with hide unused', () => {
    expect(inUsage(usage, account)).toBe(true);
    expect(hasUsage(usage)).toBe(true);
    expect(u1([usage], () => account, 10).blocks).toMatchObject([{ id: 'codex', kind: 'limits', runs: [] }]);
    expect(depleted(usage, 10)).toBe(false);
    expect(inUsage({ ...usage, resetTickets: undefined }, account)).toBe(false);
  });

  it('offers the inline action only for a current exhausted window and a positive balance', () => {
    const u: Usage = { ...usage, windows: [{ name: 'week', usedPct: 100, resetsAt: 1000 }] };
    expect(depleted(u, 999)).toBe(true);
    expect(depleted(u, 1000)).toBe(false);
    expect(depleted({ ...u, resetTickets: undefined }, 999)).toBe(false);
  });

  it('keeps retry IDs stable per connection and inventory until the provider confirms', () => {
    const app = {};
    const key = resetAttempt(app, 'a');
    expect(key).toMatch(/^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/);
    expect(resetAttempt(app, 'a')).toBe(key);
    expect(resetAttempt(app, 'b')).not.toBe(key);
    expect(resetAttempt({}, 'a')).not.toBe(key);
    clearAttempt(app, 'a');
    expect(resetAttempt(app, 'a')).not.toBe(key);
  });

  it('never transfers a draft speed choice to a new computer, account or default model', () => {
    const n: NewThread = { agentId: 'codex', text: '', access: 'plan', machineId: 'a',
      fastChoice: { agent: 'codex', machine: 'a', id: 'old' } };
    const agent = { ...account, models: [{id: 'old', name:'old', fastTier: 'priority'}, {id:'new', name:'new'}], defaultModel: 'old' } as Agent;
    const app = { agents: [agent], project: () => undefined, machine: () => ({ self: true }) } as unknown as App;
    expect(fastForSend(app, n)).toBe('old');
    expect(draftFast(n, 'b')).toBeUndefined();
    expect(draftFast({ ...n, agentId: 'codex~2' }, 'a')).toBeUndefined();
    expect(draftFast({ ...n, model: 'new' }, 'a')).toBeUndefined();
    expect(fastModel({ ...agent, installed: false })).toBeUndefined();
    agent.defaultModel = 'new';
    expect(fastForSend(app, n)).toBeUndefined();
  });
});
