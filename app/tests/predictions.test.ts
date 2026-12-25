import { expect, test } from 'vitest';
import { predictions } from '../src/lib/screens/compose/predictions';
import type { AgentEntry, UserEntry } from '../src/lib/protocol/types';

const reply = (text: string): AgentEntry => ({
  type: 'agent', state: 'done', text, id: 'a', at: 1, steps: [], agentId: 'agent',
});
const user = (text: string): UserEntry => ({ type: 'user', text, id: 'q', at: 1 });

test('ties the suggestion to a completed reply, with no generic empty prompt', () => {
  const last = reply('I fixed the issue.');
  expect(predictions([])).toBeUndefined();
  expect(predictions([last, user('thank you')])).toBeUndefined();
  expect(predictions([{ ...last, state: 'working' }])).toBeUndefined();
  expect(predictions([reply('Done.')])?.suffix('')).toBe('');
  expect(predictions([last])?.suffix('')).toBe('How can I test it?');
  expect(predictions([reply('I updated `model.ts`.')])?.suffix('What changed')).toBe(' in model.ts?');
});

test('uses recent comparisons and the person’s style without changing their input', () => {
  const pick = predictions([user('can u check Build 26?'),reply('Build 27 was faster on Windows.')])!;
  expect(pick.suffix('')).toBe('what took the longest?');
  expect(pick.suffix('Can U ')).toBe('compare it to Build 26?');
  expect(pick.suffix('can you ')).toBe('compare it to Build 26?');
  expect(pick.suffix('I also use Win')).toBe('dows');
  expect(pick.suffix('can u compare it to Build 26?')).toBe('');
});

test('learns repeated phrasing within this thread only', () => {
  const a = user('please make sure it works on mobile');
  const b = user('please make sure it works on desktop');
  const done = reply('Done.');
  expect(predictions([a, b, done])?.suffix('also make sure it ')).toBe('works on');
  expect(predictions([b, done])?.suffix('also make sure it ')).toBe('');
  expect(predictions([a, b, ...Array(16).fill(done), done])?.suffix('also make sure it ')).toBe('');
});

test('ignores commands, mentions, code, links and multiline drafts', () => {
  const pick = predictions([reply('Failed.\n```sh\nrun examplecommand\n```\nhttps://example.invalid')])!;
  for (const text of ['/what', '@can', 'how\ncan', 'do exam', '   ', 'https://exam', 'do `exam']) {
    expect(pick.suffix(text)).toBe('');
  }
  expect(pick.suffix('')).toBe('What went wrong?');
});

test('native follow-ups use the latest reply, preserve typed casing and fall back locally', () => {
  const last = reply('I fixed the issue.');
  const native = { entryId: last.id, text: 'test the fix on Linux' };
  const pick = predictions([last], native)!;
  expect(pick.suffix('')).toBe(native.text);
  expect(pick.suffix('Test the ')).toBe('fix on Linux');
  expect(pick.suffix('test the fix on Linux')).toBe('');
  expect(pick.suffix('How')).toBe(predictions([last])!.suffix('How'));
  expect(predictions([last], { ...native, entryId: 'old' })!.suffix('')).toBe('How can I test it?');
  for (const text of ['/clear', '@helper', 'line\nbreak', 'x'.repeat(161)]) {
    expect(predictions([last], { ...native, text })!.suffix('')).toBe('How can I test it?');
  }
});
