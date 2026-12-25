import { expect, it } from 'vitest';
import type { AgentEntry, Step } from '../src/lib/protocol/types';
import { helperResults } from '../src/lib/screens/thread/parts';
import { drawReply, replyMarks } from '../src/lib/screens/steps/parts';

const helper = (id: string, at: number, entryId?: string): Step => ({
  id, kind: 'agent', state: 'ok', textAt: 0, startedAt: 1,
  resultAt: { at, entryId, textAt: 2, steps: 1 }
});
const entry = (id: string, steps: Step[]): AgentEntry => ({
  type: 'agent', id, at: 1, agentId: 'codex', state: 'working', steps, text: '🌱Next'
});

it('keeps a hand-back between the words and steps it arrived between, even on another reply', () => {
  const source = entry('old', [helper('a', 5, 'now'), helper('b', 4, 'now')]);
  const current = entry('now', [0, 2].map(textAt => ({id: String(textAt), kind: 'read', state: 'ok', startedAt: 2, textAt})));
  const results = helperResults([source, current]);
  expect(results.byReply.has('old')).toBe(false);
  const marks = replyMarks(current.steps, {has:false}, [], results.byReply.get('now'));
  for (const text of [current.text, current.text + ' paragraph']) {
    expect(drawReply(text, marks)?.map(p => p.k === 'result' ? p.result.step.id : p.k === 'text' ? p.text : p.k))
      .toEqual(['steps', '🌱', 'b', 'a', 'steps', text.slice(2)]);
  }
});

it('keeps idle outcomes separate, skips running helpers and children, and supports old histories', () => {
  const source = entry('old', [
    {...helper('child', 1), parent:'live'}, {...helper('live', 2), state:'running'},
    {...helper('stop', 3), state:'stopped'}, {...helper('fail', 4), state:'failed'},
    {...helper('task-only', 4), detail:'Find where the list loads', resultAt:undefined},
    {...helper('legacy', 5), answer:'Found the loader', resultAt:undefined}
  ]);
  const {between,byReply} = helperResults([source]);
  expect(between.map(r=>r.step.id)).toEqual(['stop','fail']);
  expect(byReply.get('old')?.map(r=>r.step.id)).toEqual(['legacy']);
});
