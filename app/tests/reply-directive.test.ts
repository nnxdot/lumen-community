import { expect, it, vi } from 'vitest';
import { replyText } from '../src/lib/screens/steps/reply-text';
import { drawReply, replyMarks } from '../src/lib/screens/steps/parts';

const marker = '::browser-complete{title="Stopped checking Lumen’s sidebar"}';
it('hides only standalone browser completion metadata, even while streaming', () => {
  expect(replyText(marker)).toBe('');
  expect(replyText('Before\r\n  ' + marker + '\r\nAfter')).toBe('Before\r\nAfter');
  for (let i = 2; i <= marker.length; i++) expect(replyText(marker.slice(0, i), true)).toBe('');
  for (const text of ['Use ' + marker, marker + ' means done', '    ' + marker, '::other{}',
    '~~~txt\n' + marker + '\n~~~', '````\n```\n' + marker + '\n````']) expect(replyText(text)).toBe(text);
});

it('preserves step positions and merges steps separated only by a hidden marker', () => {
  const before = 'Checked 🔍';
  const marks = replyMarks([before.length, before.length + marker.length].map((textAt, i) =>
    ({ id: String(i), kind: 'run' as const, state: 'ok' as const, startedAt: 1, textAt })), {has: false});
  const parts = drawReply(before + marker + 'Finished', marks);
  expect(parts?.map(p => p.k === 'text' ? p.text : p.k)).toEqual([before, 'steps', 'Finished']);
  expect(parts?.[1]).toMatchObject({steps: [{id:'0'}, {id:'1'}]});
});

it('leaves browser metadata out of read-aloud', async () => {
  const { voice } = await import('../src/lib/voice/voice.svelte');
  const say = vi.spyOn(voice, 'say').mockResolvedValue(undefined);
  try {
    await voice.read('reply', marker + '\nDone.');
    expect(say.mock.calls[0]?.[0]).toBe('Done.');
  } finally {
    say.mockRestore();
    voice.reading = null;
  }
});
