import { expect, it } from 'vitest';
import type { Step } from '../src/lib/protocol/types';
import { drawReply, replyMarks } from '../src/lib/screens/steps/parts';

const marks = (...positions: number[]) => replyMarks(positions.map((textAt, i): Step => ({
  id: String(i), textAt, startedAt: i, kind: i % 2 ? 'tool' : 'run', state: 'ok',
})), { has: false });
const show = (text: string, positions: number[], streaming = false, agent = 'codex') =>
  drawReply(text, marks(...positions), streaming, agent)?.map(p =>
    p.k === 'text' ? p.text.trim() : p.k === 'steps' ? p.steps.map(s => s.id) : p.k);

it('keeps late Codex text with the same update across MCP and command starts, including saved replies', () => {
  const one = 'I’ll check the verification steps. Then I’ll check the links.';
  const two = 'Both PRs are open. That step checks syntax. The guides cover `0.5.0-alpha.1`.';
  const text = '\n\n' + one + '\n\n' + two + '\n\nDone.';
  const cuts = [0, text.indexOf(' steps'), 2 + one.length, text.indexOf(' step checks'), text.indexOf('0.5'), text.indexOf('\n\nDone')];
  for (const agent of ['codex', 'codex~work']) {
    for (const live of [true, false]) {
      expect(show(text, cuts, live, agent)).toEqual([['0'], one, ['1','2'], two, ['3','4','5'], 'Done.']);
    }
  }
  expect(show('one two', [3], false, 'claude')).toEqual(['one', ['0'], 'two']);
});

it('keeps the step visible as text grows and stops moving it at the next line', () => {
  const start = 'Checking 🔍 `';
  const m = marks(start.length);
  for (const tail of ['', 'a', 'abc`', 'abc` now.', 'abc` now.\n\nNext.']) {
    const parts = drawReply(start + tail, m, true, 'codex')!;
    expect(parts[0]).toMatchObject({ key: 't:0', text: start + tail.split('\n')[0] });
    expect(parts[1]).toMatchObject({ key: 's:0', k: 'steps' });
    if (tail.endsWith('Next.')) expect(parts[2]).toMatchObject({ text:'Next.' });
  }
});

it('preserves line boundaries, fenced code, and step order on a crowded line', () => {
  const text = 'First\r\nSecond\n```ts\nconst x = 1;\n```\nLast';
  expect(show(text, [5,7, text.indexOf('x ='), text.length])).toEqual([
    'First', ['0','1'], 'Second\n```ts\nconst x = 1;\n```', ['2'], 'Last', ['3'],
  ]);
  const many = Array.from({length: 500}, (_,i) => i + 1);
  const line = 'x'.repeat(2000);
  expect(show(line, many)).toEqual([line, many.map((_,i) => String(i))]);
});

it('does not expose a partial browser marker before an overlapping tool', () => {
  const prefix = 'Checking.\n\n::browser-com';
  expect(show(prefix, [prefix.length - 2], true)).toEqual(['Checking.', ['0']]);
  expect(show(prefix + 'plete{title="Saved"}\n\nFinished.', [prefix.length - 2])).toEqual(['Checking.', ['0'], 'Finished.']);
});

it('leaves the legacy summary intact when a helper has no position', () => {
  const step: Step = { id: 'helper', kind: 'agent', state: 'ok', startedAt: 1 };
  const result = { key: 'done', step, agentId: 'codex', at: 2 };
  expect(replyMarks([step], { has: false }, [], [result])).toBeNull();
  step.resultAt = { at: 2, entryId: 'reply', textAt: 3, steps: 1 };
  const positioned = replyMarks([step], { has: false }, [], [result]);
  const parts = drawReply('One line.\n\nNext.', positioned, true, 'codex');
  expect(parts?.map(p => p.k === 'text' ? p.text : p.k)).toEqual(['agents', 'One line.', 'result', 'Next.']);
});
