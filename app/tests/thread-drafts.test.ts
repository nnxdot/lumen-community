import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import { ThreadView } from '../src/lib/state/thread.svelte';

function session() {
  const threadUpdate = vi.fn(async (_data: { id: string; draft: string }) => {});
  const app = { pendingDrafts: new Map(), engine: { threadUpdate } } as unknown as App;
  const open = (id = 't') => new ThreadView(app, id).composer;
  return { open, threadUpdate, app };
}

describe('a draft belongs to the thread across composer mounts', () => {
  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { vi.useRealTimers(); });

  it('keeps an edit through view eviction, without letting a stale open win after autosave', async () => {
    const { open, threadUpdate, app } = session();
    const d = open();
    const version = d.version;
    d.edit('first');
    const whileDirty = d.version;
    expect(open()).toBe(d);
    expect(open('elsewhere').text).toBe('');
    d.edit('first\nsecond');
    await vi.advanceTimersByTimeAsync(701);
    expect(threadUpdate).toHaveBeenCalledExactlyOnceWith({ id: 't', draft: 'first\nsecond' });
    expect(app.pendingDrafts.size).toBe(0);
    d.restore('older', version);
    d.restore('', whileDirty);
    expect(d.text).toBe('first\nsecond');
    d.restore('from another device', d.version);
    expect(d.text).toBe('from another device');
    d.restore(undefined, d.version);
    expect(d.text).toBe('');
  });

  it('writes a clear after an in-flight save and cancels the older debounce', async () => {
    const { open, threadUpdate } = session();
    const d = open();
    let release!: () => void;
    threadUpdate.mockImplementationOnce(() => new Promise<void>(resolve => { release = resolve; }));
    d.edit('earlier');
    await vi.advanceTimersByTimeAsync(701);
    d.edit('sent');
    await d.send('sent', async () => true);
    expect(open().text).toBe('');
    expect(threadUpdate).toHaveBeenCalledTimes(1);
    release();
    await vi.advanceTimersByTimeAsync(2000);
    expect(threadUpdate.mock.calls.map(([p]) => p.draft)).toEqual(['earlier', '']);
    expect(d.text).toBe('');
  });

  it('retries an offline clear before accepting the old draft on reconnect', async () => {
    const { app, open, threadUpdate } = session();
    const d = open();
    app.status = 'closed';
    threadUpdate.mockRejectedValueOnce(new Error('offline'));
    d.edit('old draft');
    await d.send('old draft', async () => true);
    expect(open()).toBe(d);
    const pending = d.version;
    app.status = 'open';
    d.reconnect();
    await vi.advanceTimersByTimeAsync(1);
    d.restore('old draft', pending);
    expect(d.text).toBe('');
    expect(threadUpdate).toHaveBeenCalledTimes(2);
    expect(app.pendingDrafts.size).toBe(0);
  });

  it.each([true, false])('new input wins over an older send (success = %s)', async (ok) => {
    const { open, threadUpdate } = session();
    const d = open();
    d.edit('sent');
    let finish!: (ok: boolean) => void;
    const sent = d.send('sent', () => new Promise(resolve => { finish = resolve; }));
    expect(open().text).toBe('');
    open().edit('next');
    finish(ok);
    await sent;
    await vi.advanceTimersByTimeAsync(800);
    expect(d.text).toBe('next');
    expect(threadUpdate).toHaveBeenCalledExactlyOnceWith({ id: 't', draft: 'next' });
  });

  it('restores failed sends after a switch unless the person deliberately cleared a newer edit', async () => {
    const { open } = session();
    const d = open();
    d.edit('keep me');
    await d.send('keep me', async () => false);
    expect(d.text).toBe('keep me');
    await d.send('keep me', async () => {
      open().edit('other');
      open().edit('');
      return false;
    });
    expect(d.text).toBe('');
  });
});

describe('inline reply context', () => {
  const quote = { id: 'e-1', author: 'Codex', excerpt: 'Try this' };
  it('restores a quote without inserting the excerpt into the textarea', async () => {
    const { open, threadUpdate } = session();
    const d = open();
    d.edit('sure');
    d.setReply(quote);
    const saved = threadUpdate.mock.calls[0][0].draft;
    const fresh = session().open();
    fresh.restore(saved, fresh.version);
    expect(fresh.reply).toEqual(quote);
    expect(fresh.text).toBe('sure');
    fresh.setReply();
    expect(fresh.text).toBe('sure');
    expect(fresh.reply).toBeUndefined();
  });
  it('restores a failed send, consumes successful replies, and leaves a newer reply alone', async () => {
    const d = session().open();
    d.edit('yes');
    d.setReply(quote);
    await d.send('yes', async () => false);
    expect(d.reply).toEqual(quote);
    expect(d.text).toBe('yes');
    await d.send('yes', async () => true);
    expect(d.reply).toBeUndefined();
    d.setReply(quote);
    await d.send('old', async () => { d.edit('new'); d.setReply({ ...quote, id: 'e-2' }); return false; });
    expect(d.reply?.id).toBe('e-2');
    expect(d.text).toBe('new');
  });
});
