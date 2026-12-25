import { expect, it } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import { streamPicture } from '../src/lib/media/files';
import { ink, preview, type Source } from '../src/lib/screens/compose/inline-draft';
import { messagePictures, syncImages } from '../src/lib/screens/compose/image-references';
import { imageRead, recentPictures } from '../src/lib/screens/steps/image-read';
import type { Draft } from '../src/lib/state/work.svelte';

const file = (name: string): Draft => ({ name, mime: 'application/octet-stream', key: name, size: 10, sent: 0 });

it('keeps references in attachment order when placed at different carets and renumbers after a failed upload', () => {
  const images = [file('a.jpg'), file('a.txt')];
  const first = syncImages(images, 'ending', 6);
  expect(first.text).toBe('ending (image 1 jpg) ');
  images.push(file('b.PNG'));
  const second = syncImages(images, first.text, 0);
  expect(second.text).toBe('(image 2 png) ending (image 1 jpg) ');
  expect(second.pos).toBe('(image 2 png) '.length);
  images[0].error = 'failed';
  expect(syncImages(images, second.text, 0).text.trim()).toBe('(image 1 png) ending');
  expect(syncImages(images, 'typed over it', 4).text).toBe('typed over it');
});

it('only local, successful or running image reads trigger a preview', () => {
  const read = { kind:'read', id:'i', state:'ok', startedAt:0 } as const;
  for (const path of ['a/b.PNG', 'C:\\a\\b.jpg', '/tmp/image.webp']) expect(imageRead({ ...read, path })).toBe(true);
  for (const path of ['https://a.png', 'data:image/png,a.png', '//share/a.png', '\\\\host\\a.png', 'a.png.js']) expect(imageRead({ ...read, path })).toBe(false);
  expect(imageRead({ ...read, path:'a.png', state:'denied' })).toBe(false);
  expect(imageRead({ ...read, path:'a.png', kind:'write' })).toBe(false);
});

it('groups a picture with its words and preserves unreferenced files and unmatched markers', () => {
  const a = { id: '1', name: 'a.png', size: 1, kind: 'image', mime: 'image/png' } as const;
  const b = { ...a, id: '2', name: 'b.png' };
  const f = { ...a, id: '3', kind: 'file' } as const;
  const { parts, rest } = messagePictures('see (image 2 png) then (image 3 png)', [a,f,b]);
  expect(parts).toEqual([{ words: 'see ', picture: b }, { words: ' then (image 3 png)' }]);
  expect(rest).toEqual([a,f]);
});
it('styles inline Markdown without moving any native selection offsets', () => {
  const raw = '👋 **hi** and ~~no~~';
  const tokens = ink(raw, true);
  expect(tokens.map(t => t.raw).join('')).toBe(raw);
  expect(tokens.find(t => t.style === 'strong')).toMatchObject({ raw: 'hi', offset: 5 });
  expect(tokens.find(t => t.style === 'strike')?.raw).toBe('no');
  expect(ink(raw, false)).toEqual([{ raw, offset: 0, style: '' }]);
});

it('retains only the last three distinct readable image references', () => {
  const paths = ['old.png','one.png','two.jpg','a.ts','three.png','one.png','https://example.com/a.png','failed.png'];
  expect(recentPictures(paths.map((path,i)=>({path, id:String(i), kind:'read', startedAt:i,
    state:path === 'failed.png' ? 'failed' : 'ok'})))).toEqual(['two.jpg','three.png','one.png']);
});

it('bounds remote previews, stops reading on abort, and does not cache an explicitly opened file', async () => {
  let reads = 0;
  const transfer = new AbortController();
  const app = {client:true,has:()=>true,engine:{call:async () => {
    reads++;
    if (reads === 2) transfer.abort();
    return {total:reads === 1 ? 8*1024*1024 : reads===2 ? 10 : 1, mime:'image/png', data:'AA==', name:'a.png'};
  }}} as unknown as App;
  const view = new AbortController();
  await expect(streamPicture(app,'t','a.png',view.signal,true)).rejects.toMatchObject({why:'big'});
  expect(reads).toBe(1);
  await expect(streamPicture(app,'t','a.png',transfer.signal,true)).rejects.toMatchObject({name:'AbortError'});
  expect(reads).toBe(2);
  const image = await streamPicture(app,'t','a.png',view.signal);
  const next = await streamPicture(app,'t','a.png',view.signal);
  expect(image.url).not.toBe(next.url);
  expect(reads).toBe(4);
  view.abort();
});

it('keeps image and file references with exact offsets beyond the rich preview limits', () => {
  const refs = new Map<string, Source>([
    ['(image 1 png)', { kind: 'image', key: 'a', label: 'photo.png' }],
    ['@file.md', { kind: 'file', key: 'file.md', label: 'file.md' }],
  ]);
  for (const body of ['x'.repeat(65537), 'x\n'.repeat(2001)]) {
    const text = '(image 1 png) ' + body + ' @file.md';
    const [row] = preview(text, refs, true);
    expect(row.pieces.map(p => p.raw).join('')).toBe(text);
    expect(row.pieces.flatMap(p => p.source?.kind ?? [])).toEqual(['image', 'file']);
    for (const piece of row.pieces) expect(text.slice(piece.from, piece.to)).toBe(piece.raw);
    expect(preview(text, new Map(), true)).toEqual([]);
  }
});
