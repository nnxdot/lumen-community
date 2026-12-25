import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import { addToDraft, decodeShare, desktopShare } from '../src/lib/screens/compose/desktop-share.svelte';
import type { App } from '../src/lib/state/app.svelte';

function batch(...values: string[]) {
  const chunks = values.map(v => new TextEncoder().encode(v));
  const result = new ArrayBuffer(chunks.reduce((n, c) => n + 4 + c.length, 0));
  let pos = 0;
  for (const c of chunks) {
    new DataView(result).setUint32(pos, c.length, true);
    new Uint8Array(result, pos + 4, c.length).set(c);
    pos += 4 + c.length;
  }
  return result;
}

describe('desktop shares', () => {
  it('reviews mixed local files and keeps shortcuts as inert text', () => {
    const got = decodeShare(['/tmp/a.txt', 'C:\\pics\\a.GIF', '/tmp/b.pdf', '/tmp/site.url'],
      batch('Review me', 'GIF89a123', '%PDF-1.4', '[InternetShortcut]\r\nURL=https://example.invalid/path'));
    expect(got.text).toBe('Review me\n\nhttps://example.invalid/path');
    expect(got.files.map(f => [f.name, f.type])).toEqual([['a.GIF','image/gif'], ['b.pdf','application/pdf']]);
  });
  it('rejects incomplete batches, misleading extensions, oversized text, active content and non-web shortcuts', () => {
    for (const [path, text] of [['a.png','<svg/>'], ['a.pdf','wrong'], ['a.txt','a\0b'], ['a.txt','x'.repeat(65537)],
      ['a.url','URL=file:///tmp/private'], ['a.url','URL=javascript:alert(1)'], ['a.url','URL=https://a\nURL=https://b']]) {
      expect(() => decodeShare([path], batch(text))).toThrow();
    }
    expect(() => decodeShare(['a.txt'], batch('a','b'))).toThrow();
    expect(() => decodeShare(['a.txt'], batch('a').slice(0,4))).toThrow();
    expect(() => decodeShare(Array(11).fill('a.txt'), batch())).toThrow();
  });
  it('stages nothing until accepted, appends to an open draft or creates a distinct draft', () => {
    const edit = vi.fn(), attach = vi.fn(), startNew = vi.fn();
    const app = { status: 'open', focusComposer: 0, view: 'item', chat: 'one', sel: 'one', has: () => true,
      detail: {id:'one', loaded:true, draft:'Keep', composer:{edit}}, startNew, newKey:'two', newThread:{text:''} } as unknown as App;
    const share = decodeShare(['note.txt','a.pdf'],batch('Add', '%PDF-1.5'));
    const inbox = desktopShare(app);
    inbox.offer = { id:1, paths:['a.pdf'], text:'' };
    inbox.offer = null;
    expect(edit).not.toHaveBeenCalled();
    expect(attach).not.toHaveBeenCalled();
    expect(startNew).not.toHaveBeenCalled();
    expect(addToDraft(app,share,true,attach)).toBe(true);
    expect(edit).toHaveBeenCalledWith('Keep\n\nAdd');
    expect(attach).toHaveBeenCalledWith(app,'one',share.files);
    expect(addToDraft(app,share,false,attach)).toBe(true);
    expect(startNew).toHaveBeenCalledOnce();
    expect(app.newThread?.text).toBe('Add');
    expect(attach).toHaveBeenCalledWith(app,'new:two',share.files);
    expect(addToDraft({...app, guest:{}} as unknown as App,share,false,attach)).toBe(false);
    expect(attach).toHaveBeenCalledTimes(2);
  });
  it('registers alternate desktop targets without changing defaults', () => {
    const read = (file: string) => readFileSync(new URL('../src-tauri/' + file, import.meta.url),'utf8');
    expect(read('Info.plist')).toContain('<key>LSHandlerRank</key><string>Alternate</string>');
    const win = JSON.parse(read('tauri.windows.conf.json')).bundle;
    expect(win.fileAssociations).toBeUndefined();
    const hooks = read(win.windows.nsis.installerHooks);
    expect(hooks).toContain('CreateShortCut "$SENDTO');
    expect(hooks).toContain('Delete "$SENDTO');
    expect(hooks).not.toContain('WriteReg');
    for (const target of ['deb','rpm']) {
      const desktop = read(JSON.parse(read('tauri.linux.conf.json')).bundle.linux[target].desktopTemplate);
      expect(desktop).toContain('Exec=lumen-next %F');
      expect(desktop).toContain('application/pdf;text/plain');
    }
  });
});
