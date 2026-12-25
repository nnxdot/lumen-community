// r27-steer, second task: Sam's 97 (every agent steered; the line under a working thread's box) and 98 (the quiet
// "Told <helper>: …" line, and the agent's own steer_helper call kept out of the step list).
import { describe, expect, it } from 'vitest';
import { whenSent } from '../src/lib/screens/compose/helpers-at-work';
import { stepLine } from '../src/lib/screens/steps/stepline';
import { isSteerCall, withoutAgents } from '../src/lib/screens/steps/subagents';
import { queuedJustNow } from '../src/lib/state/work.svelte';
import type { QueuedMessage, Step } from '../src/lib/protocol/types';
import type { App } from '../src/lib/state/app.svelte';

const o = { agent: 'Cursor', helpers: 0, waitingAgents: 0, mac: true };
const step = (id: string, over: Partial<Step> = {}): Step => ({ id, kind: 'tool', state: 'ok', startedAt: 1, ...over });

describe('every agent is steered (97)', () => {
  it('the steer key goes now for an agent that cannot be told mid-reply', () => {
    expect(whenSent({ ...o, tell: true, midReply: false })).toBe('Queued · ⌘↵ sends it now');
  });
  it('a plain send beside its helpers still waits for such an agent, and the line says the key goes now', () => {
    expect(whenSent({ ...o, tell: true, midReply: false, helpers: 1 })).toBe('Queued · ⌘↵ sends it now');
    expect(whenSent({ ...o, tell: true, midReply: true, helpers: 1 })).toBe('Goes in now · helpers work on');
  });
  it('an engine before steer-all: as before', () => {
    expect(whenSent({ ...o, tell: false, midReply: false, helpers: 1 })).toBe('Queued · helpers work on');
    expect(whenSent({ ...o, tell: false })).toBe('It is queued until this reply ends');
  });
  it('the steer key finds a message it queued that names models, as one with files', () => {
    const queue: QueuedMessage[] = [
      { id: 'q1', at: 1, text: 'ask @gpt too' },
      { id: 'q2', at: 2, text: 'ask @gpt too', mentions: [{ kind: 'model', id: 'gpt', start: 4, end: 8 } as never] },
    ];
    const app = { detail: { id: 't', queue } } as unknown as App;
    expect(queuedJustNow(app, 't', 'ask @gpt too')).toBe('q2');
  });
});

describe('a main agent steers its helpers (98)', () => {
  it('a told step reads "Told <helper>:" with its words, quiet', () => {
    const l = stepLine(step('t1', { told: 'h1', title: 'Codex', detail: 'Only look in src/' }));
    expect(l).toMatchObject({ verb: 'Told Codex:', note: 'Only look in src/', quiet: true });
  });
  it('the agent\'s own steer_helper call goes where the told line shows, and the told line under its card', () => {
    const card = step('h-h1', { kind: 'agent', thread: 'h1', state: 'running' });
    const call = step('c1', { title: 'mcp__lumen__steer_helper' });
    const told = step('t1', { told: 'h1', parent: 'h-h1', title: 'Codex', detail: 'x' });
    const read = step('r1', { kind: 'read', path: 'a.rs' });
    expect(isSteerCall(call)).toBe(true);
    expect(withoutAgents([card, call, told, read]).map((s) => s.id)).toEqual(['r1']);
    // A helper from an earlier part: its told line stands in the list (no card here), its call still hidden.
    const loose = step('t2', { told: 'h9', title: 'Codex', detail: 'y' });
    expect(withoutAgents([call, loose, read]).map((s) => s.id)).toEqual(['t2', 'r1']);
  });
});
