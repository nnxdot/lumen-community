import { expect, test } from 'vitest';
import { quoteOf, splitReply, withReply } from '../src/lib/state/inline-reply';

test('ordinary messages are untouched, including Markdown and pasted code', () => {
  for (const text of ['hello', '> words', 'copy\n\n> In reply to A [entry x]\n> one\nnot quoted', 'sample\n\n> In reply to A [entry x]\n> ']) {
    expect(withReply(text)).toBe(text);
    expect(splitReply(text)).toEqual({ text });
  }
});

test('reply context stays distinct from the new message across draft and send', () => {
  for (const text of ['', '  keep this  ', 'no\n\n> a different quote']) {
    const reply = quoteOf('result:e-123:s-45', 'Gemini', 'first\r\n\r\n  code\n> nested');
    expect(reply?.excerpt).toBe('first\n\n  code\n> nested');
    expect(splitReply(withReply(text, reply))).toEqual({ text, reply });
  }
});

test('bounds long replies without breaking unicode, rejects missing sources', () => {
  expect(quoteOf('bad]', 'Someone', 'text')).toBeUndefined();
  expect(quoteOf('e-1', 'You', ' ')).toBeUndefined();
  const reply = quoteOf('e-1', 'You', 'x'.repeat(3998) + '🌱more');
  expect(reply?.excerpt).toBe('x'.repeat(3998) + '…');
});
