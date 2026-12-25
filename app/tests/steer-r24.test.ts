// r24-steer: what the line under a working thread's box says a message will do, and the helpers it counts.
import { describe, expect, it } from 'vitest';
import { helpersAtWork, whenSent } from '../src/lib/screens/compose/helpers-at-work';
import type { AgentEntry, Entry, Step } from '../src/lib/protocol/types';

const step = (id: string, over: Partial<Step> = {}): Step => ({ id, kind: 'run', state: 'running', startedAt: 1, ...over });
const part = (steps: Step[], over: Partial<AgentEntry> = {}): AgentEntry => ({ type: 'agent', id: 'a', at: 1, agentId: 'claude', state: 'working', text: '', steps, ...over });
const you = (text: string): Entry => ({ type: 'user', id: 'u', at: 1, text }) as Entry;

describe('helpers at work', () => {
  it('counts running sub-agents, background commands, watches and Lumen helpers in the live part', () => {
    const steps = [
      step('own'),
      step('task', { kind: 'agent' }),
      step('bg', { background: true, command: 'npm run dev' }),
      step('w', { background: true, watch: true }),
      step('lumen', { kind: 'agent', thread: 't-helper' }),
      step('kid', { parent: 'task' }),
      step('done', { kind: 'agent', state: 'ok' }),
    ];
    expect(helpersAtWork([you('go'), part(steps)])).toBe(4);
  });
  it('none while the agent alone works, or once the reply has ended', () => {
    expect(helpersAtWork([part([step('own')])])).toBe(0);
    expect(helpersAtWork([part([step('task', { kind: 'agent' })], { state: 'done' })])).toBe(0);
    expect(helpersAtWork(undefined)).toBe(0);
  });
  it('reads the last part only (what still works goes on below her words)', () => {
    const before = part([step('task', { kind: 'agent', state: 'running' })], { state: 'done', goesOn: true });
    expect(helpersAtWork([before, you('hi'), part([])])).toBe(0);
    expect(helpersAtWork([before, you('hi'), part([step('task', { kind: 'agent' })])])).toBe(1);
  });
  it('what the shell says it only waits on counts too', () => {
    expect(helpersAtWork([], { agents: 1, commands: 1, since: 1 })).toBe(2);
  });
});

describe('the line under the box', () => {
  const o = { agent: 'Claude Code', mac: true, helpers: 0, waitingAgents: 0 };
  it('with helpers at work: to the agent now where it can be told, else queued, and the helpers work on', () => {
    expect(whenSent({ ...o, tell: true, helpers: 2 })).toBe('Goes in now · helpers work on');
    expect(whenSent({ ...o, agent: 'Cursor', tell: false, helpers: 1 })).toBe('Queued · helpers work on');
  });
  it('without helpers: as before', () => {
    expect(whenSent({ ...o, tell: true })).toBe('Queued · ⌘↵ sends it now');
    expect(whenSent({ ...o, tell: true, mac: false })).toBe('Queued · Ctrl ↵ sends it now');
    expect(whenSent({ ...o, tell: false })).toBe('It is queued until this reply ends');
    expect(whenSent({ ...o, tell: true, waitingAgents: 1 })).toBe('Goes to Claude Code now');
  });
});
