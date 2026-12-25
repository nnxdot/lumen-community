import { expect, it } from 'vitest';
import { botAsides } from '../src/lib/bots/asides';
import { expression, blots } from '../src/lib/bots/palette';
import type { NoticeEntry } from '../src/lib/protocol/types';

function answer(id: string, botId: string, relatedEntry?: string): NoticeEntry {
  return {type:'notice', id, at:1, notice:'bot-note', relatedEntry, bot:{kind:'answer',botId}};
}

it('keeps each bot’s aside under its original message in arrival order', () => {
  const first = answer('a','scout');
  const replies = [answer('b','scout','a'),answer('c','scout','a')];
  const result = botAsides([first,answer('z','lumi','a'),...replies]);
  expect(result.replies.get('a')).toEqual(replies);
  expect([...result.nested]).toEqual(['b','c']);
});

it('keeps a reply readable until its parent loads, and never nests under another reply', () => {
  const replies = [answer('a','lumi','unloaded'),answer('c','lumi','a')];
  expect(botAsides(replies).nested.size).toBe(0);
});

it('selects only Blots, including for legacy and unknown faces', () => {
  expect(blots).toHaveLength(20);
  for (const key of blots) expect(expression(key,'L')).toBe(key);
  expect(expression(undefined,'LM')).toBe('wink');
  expect(expression('__proto__','SC')).toBe('mlem');
  expect(blots).toContain(expression('old','AB'));
});
