// Round 16, lane answer (docs/TURNS.md, "An answer carries the work on"): a question card answered just after its
// question had gone (its turn stopped, the engine started again) sends her answer to the agent as her message, never
// only a bubble and never lost; a part of a reply that went on below her words before it said anything is not drawn.
import { describe, expect, it } from 'vitest';
import { EngineError } from '../src/lib/protocol/types';
import type * as P from '../src/lib/protocol/types';
import { answerWords, submit, toggle } from '../src/lib/screens/cards/qstate.svelte';
import { quietPart } from '../src/lib/screens/thread/parts';
import { foldQuestions } from '../src/lib/screens/thread/agent-questions';
import { stepLine } from '../src/lib/screens/steps/stepline';
import { WA } from '../src/lib/words-answer';

describe('answered Lumen tool calls in older conversations', () => {
  const before: P.AgentEntry = { type: 'agent', id: 'e1', agentId: 'codex', at: 1, text: 'One thing.', state: 'done', steps: [], goesOn: true };
  const user: P.UserEntry = { type: 'user', id: 'u', at: 3, text: 'Continue' };
  const ask: P.Step = { id: 'q', kind: 'tool', state: 'ok', startedAt: 2, title: 'mcp__lumen__ask_user',
    detail: JSON.stringify({ choices: ['Continue', 'Cancel'], question: 'Resume?' }) };
  const after: P.AgentEntry = { ...before, id: 'e2', at: 3, goesOn: false, text: 'Resuming.', steps: [ask] };

  it('shows a readable question once, above the answer, without touching the stored step', () => {
    const history = foldQuestions([before, user, after]);
    const first = history[0] as P.AgentEntry;
    expect(stepLine(first.steps[0])).toMatchObject({ verb: 'Asked', obj: '“Resume?”' });
    expect(first.steps[0]).toMatchObject({ state: 'ok', textAt: before.text.length });
    expect(history[1]).toBe(user);
    expect(history[2]).toMatchObject({ steps: [], text: 'Resuming.' });
    expect(after.steps).toEqual([ask]);
    expect(before.steps).toEqual([]);
  });

  it('keeps the saved question and drops only its trailing copy, even while streaming', () => {
    const saved = { ...before, text: '', steps: [{ ...ask, title: 'Question', detail: 'Resume?', answer: user.text }] };
    const next = { ...ask, id: 'next', startedAt: 3, state: 'running' as const };
    const history = foldQuestions([saved, user, { ...after, state: 'working', steps: [{ ...ask, state: 'running' }, next] }]);
    expect(history[0]).toBe(saved);
    expect(history[2]).toMatchObject({ steps: [next] });
  });

  it('leaves steers, missing pages, concurrent questions and unrelated tools alone', () => {
    const other = { ...ask, id: 'other', title: 'mcp__other__ask_user' };
    for (const rows of [
      [before, { ...user, steered: 3 }, after], [user, after],
      [before, user, { ...after, steps: [other] }],
      [before, user, { ...after, steps: [ask, { ...ask, id: 'parallel' }] }],
      [{ ...before, steps: [{ ...ask, title: 'Question', answer: user.text, textAt: 1 }] }, user, after],
    ]) expect(foldQuestions(rows)).toEqual(rows);
  });
});

const pd: P.QuestionPending = {
  type: 'question',
  id: 'q-1',
  threadId: 't-1',
  at: 1,
  text: 'Which parts should I do?',
  choices: [
    { id: 'c1', title: 'Timing & engine designs' },
    { id: 'c2', title: 'Config design' },
    { id: 'c3', title: 'DSP + test thresholds' },
  ],
  allowText: true,
  multi: true,
} as P.QuestionPending;

/** Just enough of the App for a card: the engine's answer, what it sends, what it says. */
function fakeApp(answer: () => Promise<void>) {
  const calls: { method: string; params: unknown }[] = [];
  const said: string[] = [];
  const failed: unknown[] = [];
  const app = {
    shells: new Map([['t-1', { id: 't-1', agentId: 'opencode' }]]),
    engine: { pendingAnswer: answer },
    agentName: () => 'OpenCode',
    out: async (method: string, params: unknown) => (calls.push({ method, params }), { queued: false }),
    say: (t: string) => said.push(t),
    fail: (e: unknown) => (failed.push(e), true),
    warn: () => {},
    answers: new Map<string, { text: string }>(),
    held: null as string | null,
  };
  return { app, calls, said, failed };
}

describe('r16 answer', () => {
  it('an answer to a question that had gone goes as her message', async () => {
    const { app, calls, said, failed } = fakeApp(async () => {
      throw new EngineError('conflict', 'already answered or withdrawn');
    });
    for (const c of ['c1', 'c2', 'c3']) toggle(pd, 0, c);
    const words = answerWords(pd);
    expect(words).toBe('Timing & engine designs, Config design, DSP + test thresholds');
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect(await submit(app as any, 't-1', pd)).toBe(true);
    expect(calls).toEqual([{ method: 'thread.send', params: { id: 't-1', text: words } }]);
    expect(said).toEqual([WA.sentInstead('OpenCode')]);
    expect(app.answers.get('t-1')?.text).toBe(WA.sentInstead('OpenCode'));
    expect(failed).toEqual([]);
  });
  it('any other refusal is said, and nothing is sent', async () => {
    const { app, calls, failed } = fakeApp(async () => {
      throw new EngineError('bad-request', 'one answer for each question');
    });
    toggle(pd, 0, 'c1');
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    expect(await submit(app as any, 't-1', pd)).toBe(false);
    expect(calls).toEqual([]);
    expect(failed.length).toBe(1);
  });
  it('a part that went on before it said anything is not drawn; one that said something is', () => {
    const part = { type: 'agent', id: 'e', at: 1, agentId: 'claude', state: 'done', text: '', steps: [], goesOn: true } as P.AgentEntry;
    expect(quietPart(part)).toBe(true);
    expect(quietPart({ ...part, text: 'One question first.' })).toBe(false);
    expect(quietPart({ ...part, goesOn: undefined })).toBe(false);
  });
});
