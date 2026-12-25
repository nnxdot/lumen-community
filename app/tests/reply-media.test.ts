import { expect, test, vi } from 'vitest';
import { imageSource, mediaExcerpt } from '../src/lib/screens/thread/reply-media';
import { editResend } from '../src/lib/state/work.svelte';
import type { App } from '../src/lib/state/app.svelte';

test('a media reply distinguishes project paths and keeps web parameters and inline bytes out of the quote', () => {
  for (const path of ['v1/flow.png', 'v2/flow.png', 'mock ups/🌱.png']) expect(imageSource(path, 'flow')).toBe(path);
  expect(imageSource('https://images.example/a.png?size=4#page', '')).toBe('https://images.example/a.png');
  expect(imageSource('data:image/png;base64,AAAA', '')).toBe('Embedded image');
  expect(imageSource('blob:local', 'Draft')).toBe('Draft');
  expect(mediaExcerpt({dataset: {path:'app.ts',line:'42',col:'3'}} as unknown as HTMLElement)).toBe('File: app.ts:42:3');
});

test('edit and resend uses only the files actually attached to the message being edited', async () => {
  const call = vi.fn(async () => ({threadId:'fork'}));
  const app = {
    detail:{id:'t',entries:[{type:'user',id:'u',attachments:[{id:'photo'},{id:'document'}]}]},
    engine:{call},select:vi.fn(),say:vi.fn()
  } as unknown as App;
  const text = 'Edit\n\n> In reply to You [entry a]\n> Image: x.png [attachment other]';
  await editResend(app, 't', 'u', text);
  expect(call).toHaveBeenLastCalledWith('thread.editResend',{id:'t',entryId:'u',text,attachments:['photo','document']});
  await editResend(app, 't', 'u', text, []);
  expect(call).toHaveBeenLastCalledWith('thread.editResend',{id:'t',entryId:'u',text});
  await editResend(app, 'another', 'u', text);
  expect(call).toHaveBeenLastCalledWith('thread.editResend',{id:'another',entryId:'u',text});
});
