// HELPERS.md in the app: a turn's sub-agents apart from its steps, what the agent left running, the quote an edit's
// change puts in the message box, and the working pill's words for a turn that only waits or has gone quiet.
import { describe, expect, it } from 'vitest';
import type { Step } from '../src/lib/protocol/types';
import { blockTime, leftRunning, quoteOf, subAgents, tally, withoutAgents } from '../src/lib/screens/steps/subagents';
import { WS, helperName } from '../src/lib/words-steps';
import { helpersWorld } from '../src/lib/engine/mock/helpers-set';

const st = (id: string, kind: Step['kind'], over: Partial<Step> = {}): Step => ({ id, kind, state: 'ok', startedAt: 0, ...over });

describe('sub-agents', () => {
  const steps = [
    st('r', 'read'),
    st('a', 'agent', { state: 'running', startedAt: 1000, title: 'Explore' }),
    st('a1', 'read', { parent: 'a' }),
    st('b', 'agent', { state: 'ok', startedAt: 2000, ms: 5000 }),
    st('c', 'run', { state: 'running', background: true, command: 'npm run dev' }),
  ];
  it('keeps them apart from the steps, with their own under them', () => {
    const a = subAgents(steps);
    expect(a.map((x) => [x.step.id, x.kids.map((k) => k.id)])).toEqual([['a', ['a1']], ['b', []]]);
    expect(withoutAgents(steps).map((s) => s.id)).toEqual(['r', 'c']);
    expect(tally(a)).toEqual({ running: 1, done: 1, failed: 0, stopped: 0 });
    expect(blockTime(a, 10_000)).toBe(9000);
    expect(helperName(a[0].step)).toBe('Explore');
    expect(helperName(a[1].step)).toBe('Sub-agent');
    expect(leftRunning(steps).map((s) => s.id)).toEqual(['c']);
  });
  it('says how many and how they stand', () => {
    expect(WS.subAgents(3)).toBe('3 sub-agents');
    expect(WS.tally({ running: 2, done: 1, failed: 0, stopped: 0 })).toBe('2 running · 1 done');
    expect(WS.pill('Claude Code', { agents: 2, since: 0 }, false)).toBe('Claude Code is running 2 sub-agents');
    expect(WS.pill('Claude Code', { commands: 1, what: 'npm run dev', since: 0 }, false)).toBe('Claude Code is waiting on npm run dev');
    expect(WS.pill('Codex', { watches: 1, what: 'gh pr checks 12', since: 0 }, false)).toBe('Codex is watching gh pr checks 12');
    expect(WS.pill('Codex', undefined, true)).toBe('Codex may be stuck');
    expect(WS.pill('Codex', undefined, false)).toBeNull();
    expect(WS.waiting({ agents: 1, commands: 2, since: 0 })).toBe('Waiting on 1 sub-agent');
    expect(WS.quiet(15)).toBe('Quiet for 15 minutes. Stop it if it seems stuck.');
    expect(WS.quiet(120)).toBe('Quiet for 2 hours. Stop it if it seems stuck.');
  });
});

describe("an edit's change", () => {
  it('goes into the message box as a quote, Fix This with its words to go on with', () => {
    const q = quoteOf('src/a.kt', [{ kind: 'hunk', text: '@@ -1 +1 @@' }, { kind: 'del', old: 12, text: 'a' }, { kind: 'add', new: 12, text: 'b' }, { kind: 'add', new: 13, text: 'c' }], true);
    expect(q).toBe('In src/a.kt, lines 12 to 13:\n```diff\n-a\n+b\n+c\n```\n\nFix this: ');
    expect(quoteOf('x', [{ kind: 'add', text: 'y' }], false)).toBe('In x:\n```diff\n+y\n```\n\n');
  });
  it('the helpers data set carries the drawing and the worst case', () => {
    const w = helpersWorld(1_000_000_000);
    const paged = w.threads.find((t) => t.shell.id === 't-paged')!;
    const a = paged.entries.find((e) => e.type === 'agent');
    expect(a?.type === 'agent' && subAgents(a.steps).length).toBe(3);
    expect(paged.shell.waitingOn?.agents).toBe(2);
    expect(w.threads.some((t) => t.shell.quietSince)).toBe(true);
  });
});
