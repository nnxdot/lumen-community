// Round 29, lane phone (docs/reports/R29-PHONE.md): a long thread that is quick to draw again (141) and a fold pressed
// while a reply writes (143).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { LONG_ID } from '../src/lib/engine/mock/long-thread';
import { App } from '../src/lib/state/app.svelte';
import { ThreadView } from '../src/lib/state/thread.svelte';
import { THREAD_TAIL, KEEP, KEEP_ENTRIES, ThreadKeep } from '../src/lib/state/thread-keep';
import { fenceEnds, replyParts, safeCut } from '../src/lib/screens/steps/parts';
import { keepParts } from '../src/lib/screens/thread/parts-keep';
import { FOLD_MS } from '../src/lib/screens/steps/fold';
import { PIN_MS } from '../src/lib/ui/follow';
import type * as P from '../src/lib/protocol/types';

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
const st = (id: string, textAt: number, more: Partial<P.Step> = {}): P.Step => ({ id, kind: 'read', state: 'ok', startedAt: 1, textAt, path: `src/${id}.ts`, ...more });
const user = (id: string, text = id): P.Entry => ({ type: 'user', id, at: 1, text });
const agent = (id: string, text: string, steps: P.Step[] = []): P.AgentEntry => ({ type: 'agent', id, at: 1, agentId: 'claude', state: 'done', text, steps });
const detail = (entries: P.Entry[], more = false): P.ThreadDetail => ({ shell: { id: 't' } as P.ThreadShell, entries, pending: [], queue: [], ...(more ? { more } : {}) });

describe('141: a reply is cut into its parts as before, reading its words once', () => {
  // The cut as it was before round 29, each place reading the words before it.
  function oldCut(text: string, at: number): number {
    let n = Math.max(0, Math.min(text.length, Math.floor(at)));
    const c = text.charCodeAt(n - 1);
    if (n > 0 && n < text.length && c >= 0xd800 && c <= 0xdbff) n--;
    const fences = text.slice(0, n).match(/^[ \t]{0,3}(```|~~~)/gm)?.length ?? 0;
    if (fences % 2 === 1) {
      const rest = text.slice(n);
      const close = /^[ \t]{0,3}(```|~~~)[^\n]*(\n|$)/m.exec(rest);
      n = close ? n + close.index + close[0].length : text.length;
    }
    return n;
  }
  it('every place lands where it did', () => {
    const texts = ['Words.\n\n```ts\nconst a = 1;\n```\n\nMore 😀 words.\n\n~~~\nx\n~~~\n', 'Open:\n```\nnot closed', '   ```\nthree\n   ```\n    ```\nfour spaces is code, not a fence\n', 'A\r\n```\r\nb\r\n```\r\n'];
    for (const t of texts) {
      const ends = fenceEnds(t);
      for (let at = 0; at <= t.length + 1; at++) expect(safeCut(t, at, ends)).toBe(oldCut(t, at));
    }
  });
  it('the parts are the same objects while only the last one grows', () => {
    const steps = [st('a', 6), st('b', 6), st('c', 14)];
    const p1 = keepParts(null, replyParts('First.\nSecond.\nThird', steps))!;
    const p2 = keepParts(p1, replyParts('First.\nSecond.\nThird and more', steps))!;
    expect(p2).not.toBe(p1);
    expect(p2.slice(0, -1)).toEqual(p1.slice(0, -1));
    for (let i = 0; i < p2.length - 1; i++) expect(p2[i]).toBe(p1[i]);
    expect(p2.at(-1)).not.toBe(p1.at(-1));
    // Nothing changed: the very list drawn.
    expect(keepParts(p2, replyParts('First.\nSecond.\nThird and more', steps))).toBe(p2);
    // A step joins the last group: that group is new, the words before it are kept.
    const p3 = keepParts(p2, replyParts('First.\nSecond.\nThird and more', [...steps, st('d', 14)]))!;
    const g = p3.find((p) => p.k === 'steps' && p.key === 's:c')!;
    expect(g).not.toBe(p2.find((p) => p.key === 's:c'));
    expect(p3[0]).toBe(p2[0]);
  });
});

describe('141: the threads she left are kept', () => {
  it('keeps the last few, newest last, each at most its newest entries', () => {
    const app = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
    const k = new ThreadKeep();
    const views = Array.from({ length: KEEP + 2 }, (_, i) => {
      const v = new ThreadView(app, 'v' + i);
      v.load(detail([user('u' + i)]));
      return v;
    });
    for (const v of views) k.put(v);
    expect(k.size).toBe(KEEP);
    expect(k.take('v0')).toBeUndefined();
    expect(k.take('v' + (KEEP + 1))).toBe(views[KEEP + 1]);
    expect(k.take('v' + (KEEP + 1))).toBeUndefined();
    // One that never drew is not kept.
    k.put(new ThreadView(app, 'never'));
    expect(k.take('never')).toBeUndefined();
    const long = new ThreadView(app, 'long');
    long.load(detail(Array.from({ length: KEEP_ENTRIES + 50 }, (_, i) => user('e' + i))));
    k.put(long);
    expect(long.entries.length).toBe(KEEP_ENTRIES);
    expect(long.entries[0].id).toBe('e50');
    expect(long.more).toBe(true);
  });

  it('the engine’s copy merges over what is drawn: the same entries stay, new ones join, a gap starts over', () => {
    const app = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
    const v = new ThreadView(app, 't');
    const a1 = agent('a1', 'one');
    v.load(detail([user('u0'), user('u1'), a1, user('u2')], true));
    const drawn = v.entries;
    const kept = v.entries[2];
    // Its newest entries again (the reply grew while she was away), and one more.
    v.refresh(detail([user('u1'), agent('a1', 'one, and two'), user('u2'), user('u3')], true));
    expect(v.entries.map((e) => e.id)).toEqual(['u0', 'u1', 'a1', 'u2', 'u3']);
    expect(v.entries[2]).toBe(kept);
    expect((v.entries[2] as P.AgentEntry).text).toBe('one, and two');
    expect(v.more).toBe(true);
    // Nothing new: the list itself is not made again.
    const now = v.entries;
    v.refresh(detail([user('u2'), user('u3')]));
    expect(v.entries).toBe(now);
    expect(drawn).not.toBe(now);
    // More came than it sent: as a first open.
    v.refresh(detail([user('x1'), user('x2')], true));
    expect(v.entries.map((e) => e.id)).toEqual(['x1', 'x2']);
  });

  it('going back to a thread draws it at once, then catches up from its newest entries', async () => {
    const m = new MockEngine(world('long'), { still: true, speed: 0 });
    const app = new App(m);
    await app.connect();
    flushSync();
    const asked: unknown[] = [];
    const open = m.threadOpen.bind(m);
    m.threadOpen = (p) => {
      asked.push(p);
      return open(p);
    };
    app.select(LONG_ID, 'thread');
    await until(() => !!app.detail?.loaded);
    const first = app.detail!;
    expect(first.id).toBe(LONG_ID);
    expect(asked.at(-1)).toEqual({ id: LONG_ID, limit: THREAD_TAIL, compact: true });
    expect(first.entries).toHaveLength(THREAD_TAIL);
    await first.loadOlder();
    app.select('t-relay', 'thread');
    await until(() => app.detail?.id === 't-relay' && app.detail.loaded);
    // She sends in it from elsewhere while she reads another thread.
    await m.call('thread.stop', { id: LONG_ID });
    await m.threadSend({ id: LONG_ID, text: 'One more thing.' });
    app.select(LONG_ID, 'thread');
    // At once: the same view, drawn, before the engine has answered.
    expect(app.detail).toBe(first);
    expect(app.detail!.loaded).toBe(true);
    await until(() => app.detail!.entries.some((e) => e.type === 'user' && e.text === 'One more thing.'));
    expect(asked.at(-1)).toEqual({ id: LONG_ID, limit: THREAD_TAIL, compact: true });
    // What was kept before its newest entries is still there.
    expect(app.detail!.entries.length).toBeGreaterThan(THREAD_TAIL);
  });
});

describe('141: what going back asks of the computer', () => {
  it('requests a fraction of the engine default on first open and return', async () => {
    const m = new MockEngine(world('long'), { still: true, speed: 0 });
    await new App(m).connect();
    const size = async (limit?: number) => JSON.stringify(await m.threadOpen({ id: LONG_ID, ...(limit ? { limit } : {}) })).length;
    const first = await size();
    const again = await size(THREAD_TAIL);
    console.log(`long thread: a first open sends ${(first / 1024).toFixed(0)} KB, going back ${(again / 1024).toFixed(0)} KB`);
    expect(again).toBeLessThan(first / 2.5);
  });
});

describe('143: a fold pressed while a reply writes', () => {
  it('keeps the press pinned for the whole fold animation', () => {
    expect(PIN_MS).toBeGreaterThan(FOLD_MS);
  });
});
