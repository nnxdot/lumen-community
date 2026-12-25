// REMOTE.md "The outbox" (round 9): kept first, in order, once only. A stand-in engine that keeps sendIds as the real
// one does, a connection that fails before a request arrives and after it was done, and an app that stops at every
// point of a send and starts again from what it kept: every message is done exactly once, in the order written.
import { describe, expect, it } from 'vitest';
import { EngineError } from '../src/lib/protocol/types';
import { Outbox, WAITS, OLD_MS, TRIES, classify, newSendId, type OutEntry, type OutMethod, type Settled } from '../src/lib/offline/outbox.svelte';

const tick = () => new Promise((r) => setTimeout(r, 0));
async function settle(n = 20) {
  for (let i = 0; i < n; i++) await tick();
}

/** What the engine does with a sendId: does it once, keeps its reply. */
class Engine {
  ledger = new Map<string, unknown>();
  done: { method: string; text?: unknown; id?: unknown }[] = [];
  calls: string[] = [];
  /** Before the request arrives, after it was done (its reply lost), or answered. */
  fault: (n: number, m: OutMethod, p: Record<string, unknown>) => 'before' | 'after' | 'ok' | EngineError = () => 'ok';
  inFlight = 0;
  most = 0;
  hold: Promise<void> | null = null;
  async call(m: OutMethod, p: Record<string, unknown>) {
    const n = this.calls.push(String(p.sendId));
    this.inFlight++;
    this.most = Math.max(this.most, this.inFlight);
    try {
      if (this.hold) await this.hold;
      await tick();
      const f = this.fault(n, m, p);
      if (f === 'before') throw new EngineError('internal', 'disconnected');
      if (f instanceof EngineError) throw f;
      const sid = String(p.sendId);
      let reply = this.ledger.get(sid);
      if (reply === undefined) {
        reply = { queued: true };
        this.done.push({ method: m, text: p.text, id: p.id });
        this.ledger.set(sid, reply);
      }
      if (f === 'after') throw new EngineError('internal', 'disconnected');
      return reply;
    } finally {
      this.inFlight--;
    }
  }
}

/** What the device keeps: one text. A write may be made to fail. */
class Keep {
  text: string | null = null;
  writes = 0;
  failWrites = false;
  async read() {
    return this.text;
  }
  async write(t: string) {
    if (this.failWrites) return false;
    this.writes++;
    this.text = t;
    return true;
  }
}

/** The tests' clock: a pause before trying again moves it on at once. */
const clock = { t: Date.now() };
function box(engine: Engine, keep: Keep, opts: { reachable?: (m?: string) => boolean; now?: () => number; settled?: (e: OutEntry, h: Settled) => void } = {}) {
  return new Outbox({
    call: (m, p) => engine.call(m, p),
    reachable: opts.reachable ?? (() => true),
    read: () => keep.read(),
    write: (t) => keep.write(t),
    now: opts.now ?? (() => clock.t),
    settled: opts.settled,
    // Pauses before trying again, at once in the tests.
    later: (fn, ms) => {
      const t = setTimeout(() => {
        clock.t += ms;
        fn();
      }, 0);
      return () => clearTimeout(t);
    },
  });
}
const send = (o: Outbox, text: string, machineId?: string) => o.put('thread.send', { id: 't-1', text }, { threadId: 't-1', text, ...(machineId ? { machineId } : {}) });

describe('the outbox', () => {
  it('online: kept, sent at once with a sendId, and taken out', async () => {
    const e = new Engine();
    const k = new Keep();
    const o = box(e, k);
    const r = await send(o, 'hello');
    expect(r).toEqual({ queued: true });
    expect(e.done).toEqual([{ method: 'thread.send', text: 'hello', id: 't-1' }]);
    expect(e.calls[0]).toMatch(/^[A-Za-z0-9_-]{22}$/);
    expect(o.entries).toEqual([]);
    // Kept before it was sent: the first write held it.
    expect(k.writes).toBeGreaterThanOrEqual(2);
    expect(JSON.parse(k.text!).entries).toEqual([]);
  });

  it('a sendId is 22 characters and never the same', () => {
    const s = new Set(Array.from({ length: 500 }, newSendId));
    expect(s.size).toBe(500);
    for (const x of s) expect(x).toMatch(/^[A-Za-z0-9_-]{22}$/);
  });

  it('away: it waits, kept, and goes when the computer is back, in order, one at a time', async () => {
    const e = new Engine();
    const k = new Keep();
    let up = false;
    const settled: string[] = [];
    const o = box(e, k, { reachable: () => up, settled: (x, h) => settled.push(`${x.text}:${h}`) });
    for (const t of ['one', 'two', 'three']) expect(await send(o, t)).toBe(WAITS);
    expect(e.calls).toEqual([]);
    expect(JSON.parse(k.text!).entries.map((x: OutEntry) => x.text)).toEqual(['one', 'two', 'three']);
    let release!: () => void;
    e.hold = new Promise((r) => (release = r));
    up = true;
    o.pump();
    o.pump();
    await settle();
    expect(e.calls.length).toBe(1);
    release();
    e.hold = null;
    await settle(60);
    expect(e.done.map((d) => d.text)).toEqual(['one', 'two', 'three']);
    expect(e.most).toBe(1);
    expect(o.entries).toEqual([]);
    expect(settled).toEqual(['one:done', 'two:done', 'three:done']);
  });

  it('one written while others wait goes behind them, even with the computer there', async () => {
    const e = new Engine();
    let up = false;
    const o = box(e, new Keep(), { reachable: () => up });
    await send(o, 'first');
    up = true;
    // Its first try is not before the one ahead of it.
    let release!: () => void;
    e.hold = new Promise((r) => (release = r));
    o.pump();
    await settle();
    expect(await Promise.race([send(o, 'second'), tick().then(() => 'not yet')])).toBe(WAITS);
    release();
    e.hold = null;
    await settle(60);
    expect(e.done.map((d) => d.text)).toEqual(['first', 'second']);
  });

  it('a connection that fails before the request arrives, or after it was done, never loses or doubles one', async () => {
    // Each pattern: the first tries of each message fail one way or the other, then they answer.
    const patterns: ('before' | 'after')[][] = [['before'], ['after'], ['before', 'after'], ['after', 'after'], ['after', 'before', 'after']];
    for (const pattern of patterns) {
      const e = new Engine();
      let up = true;
      const per = new Map<string, number>();
      e.fault = (_n, _m, p) => {
        const sid = String(p.sendId);
        const i = per.get(sid) ?? 0;
        per.set(sid, i + 1);
        const f = pattern[i];
        if (f) up = false;
        return f ?? 'ok';
      };
      const o = box(e, new Keep(), { reachable: () => up });
      const texts = ['a', 'b', 'c', 'd'];
      for (const t of texts) await send(o, t);
      for (let round = 0; round < 20 && o.entries.length; round++) {
        await settle(10);
        // A message that may have arrived cannot be cancelled.
        for (const x of o.entries) if (x.maybe) expect(await o.cancel(x.sid)).toBe(false);
        up = true;
        o.pump();
        await settle(20);
      }
      expect(o.entries).toEqual([]);
      expect(e.done.map((d) => d.text), pattern.join(',')).toEqual(texts);
    }
    // Thousands of ticks: a setTimeout(0) is about 1 ms on Linux and a Mac, about 15.6 ms on Windows (its clock's
    // tick), where this test takes some 17 s.
  }, process.platform === 'win32' ? 60_000 : undefined);

  it('an app that stops at every point of a send and starts again from what it kept sends it once', async () => {
    // The points: after it was kept; after it was marked as being tried; after the engine did it (reply lost with the
    // app); after the reply came and before it was taken out; after it was taken out.
    for (let point = 0; point < 5; point++) {
      const e = new Engine();
      const k = new Keep();
      let o = box(e, k, { reachable: () => false });
      await send(o, 'only once');
      expect(JSON.parse(k.text!).entries.length).toBe(1);
      if (point >= 1) {
        // Marked as being tried, as attempt() does first.
        const kept = JSON.parse(k.text!);
        kept.entries[0].state = 'sending';
        k.text = JSON.stringify(kept);
      }
      if (point >= 2) {
        // The engine did it; the app never heard.
        const sid = JSON.parse(k.text!).entries[0].sid;
        await e.call('thread.send', { id: 't-1', text: 'only once', sendId: sid });
      }
      if (point >= 4) k.text = JSON.stringify({ v: 1, entries: [] });
      // The app starts again.
      o.dispose();
      o = box(e, k);
      await o.whenReady();
      if (point >= 1 && point < 4) expect(o.entries[0].maybe).toBe(true);
      o.pump();
      await settle(30);
      expect(o.entries).toEqual([]);
      expect(e.done.filter((d) => d.text === 'only once').length, `point ${point}`).toBe(1);
    }
  });

  it('refused at once online: not kept, and the refusal is the caller\'s, as before', async () => {
    const e = new Engine();
    e.fault = () => new EngineError('bad-request', 'the message is empty');
    const o = box(e, new Keep());
    await expect(send(o, ' ')).rejects.toThrow('the message is empty');
    expect(o.entries).toEqual([]);
  });

  it('refused after waiting: kept with the engine\'s words, never sent again, then removed', async () => {
    const e = new Engine();
    let up = false;
    const got: string[] = [];
    const o = box(e, new Keep(), { reachable: () => up, settled: (_x, h) => got.push(h) });
    await send(o, 'to a thread that went');
    e.fault = () => new EngineError('not-found', 'no such thread');
    up = true;
    o.pump();
    await settle(20);
    expect(o.entries[0].state).toBe('refused');
    expect(o.entries[0].why).toBe('no such thread');
    expect(got).toEqual(['refused']);
    const n = e.calls.length;
    o.pump();
    await settle(10);
    expect(e.calls.length).toBe(n);
    expect(await o.cancel(o.entries[0].sid)).toBe(false);
    expect(await o.remove(o.entries[0].sid)).toBe(true);
    expect(o.entries).toEqual([]);
  });

  it('an answer that says to try again: again after a pause, and refused after three with the computer there', async () => {
    const e = new Engine();
    let n = 0;
    e.fault = () => (n++ < 1 ? new EngineError('unavailable', 'busy') : 'ok');
    const o = box(e, new Keep());
    expect(await send(o, 'soon')).toBe(WAITS);
    await settle(30);
    expect(e.done.map((d) => d.text)).toEqual(['soon']);
    const e2 = new Engine();
    e2.fault = () => new EngineError('unavailable', 'Claude Code is not installed');
    const o2 = box(e2, new Keep());
    await send(o2, 'never');
    await settle(60);
    expect(e2.calls.length).toBe(TRIES);
    expect(o2.entries[0].state).toBe('refused');
    expect(o2.entries[0].why).toBe('Claude Code is not installed');
  });

  it('Cancel takes out one not tried yet, and it is never sent', async () => {
    const e = new Engine();
    let up = false;
    const o = box(e, new Keep(), { reachable: () => up });
    await send(o, 'keep');
    await send(o, 'cancel me');
    expect(await o.cancel(o.entries[1].sid)).toBe(true);
    up = true;
    o.pump();
    await settle(30);
    expect(e.done.map((d) => d.text)).toEqual(['keep']);
  });

  it('one made more than 13 days ago is not sent', async () => {
    const e = new Engine();
    const k = new Keep();
    let now = Date.now();
    const o = box(e, k, { reachable: () => false, now: () => now });
    await send(o, 'old words');
    now += OLD_MS + 1;
    const o2 = box(e, k, { now: () => now });
    await o2.whenReady();
    o2.pump();
    await settle(10);
    expect(e.calls).toEqual([]);
    expect(o2.entries[0].state).toBe('old');
    expect(await o2.remove(o2.entries[0].sid)).toBe(true);
  });

  it('each computer goes by itself: one that is away holds back only its own', async () => {
    const e = new Engine();
    const o = box(e, new Keep(), { reachable: (m?: string) => m !== 'm-away' });
    expect(await send(o, 'to the away one', 'm-away')).toBe(WAITS);
    expect(await send(o, 'to this one', 'm-here')).toEqual({ queued: true });
    expect(e.done.map((d) => d.text)).toEqual(['to this one']);
    expect(o.entries.map((x) => x.text)).toEqual(['to the away one']);
  });

  it('a write that fails takes nothing and sends nothing', async () => {
    const e = new Engine();
    const k = new Keep();
    k.failWrites = true;
    const o = box(e, k);
    await expect(send(o, 'not kept')).rejects.toBeInstanceOf(EngineError);
    expect(e.calls).toEqual([]);
    expect(o.entries).toEqual([]);
  });

  it('an Allow whose request changed, and a queue change whose message already went, are taken out with a note', async () => {
    const e = new Engine();
    let up = false;
    const got: string[] = [];
    const o = box(e, new Keep(), { reachable: () => up, settled: (x, h) => got.push(`${x.method}:${h}`) });
    await o.put('pending.answer', { id: 'p-1', decision: 'allow', seen: { type: 'request', id: 'p-1' } }, { threadId: 't-1', what: 'Allow once' });
    await o.put('thread.unqueue', { id: 't-1', queuedId: 'u-1' }, { threadId: 't-1' });
    e.fault = (_n, m) => (m === 'pending.answer' ? new EngineError('conflict', 'changed: the request is not the one that was on screen. Nothing was allowed.') : new EngineError('not-found', 'no such queued message'));
    up = true;
    o.pump();
    await settle(40);
    expect(got).toEqual(['pending.answer:changed', 'thread.unqueue:gone']);
    expect(o.entries).toEqual([]);
    expect(e.done).toEqual([]);
  });

  it('reads what an error means', () => {
    expect(classify(new Error('x'), 'thread.send')).toBe('transport');
    expect(classify(new EngineError('internal', 'disconnected'), 'thread.send')).toBe('again');
    expect(classify(new EngineError('unavailable', 'x'), 'thread.send')).toBe('again');
    expect(classify(new EngineError('conflict', 'changed: x'), 'pending.answer')).toBe('changed');
    expect(classify(new EngineError('conflict', 'already answered or withdrawn'), 'pending.answer')).toBe('refused');
    expect(classify(new EngineError('not-found', 'x'), 'thread.unqueue')).toBe('gone');
    expect(classify(new EngineError('not-found', 'x'), 'thread.send')).toBe('refused');
  });
});
