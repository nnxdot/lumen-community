// Round 16 (recover): the app recovers by itself (Next/docs/reports/R16-RECOVER.md). Every call has a time limit and a
// read that timed out is sent once more; while a call waits, a heartbeat asks the engine whether it is there, and two
// unanswered pings end what waits with the reason and say the connection closed, until a ping is answered again; with
// nothing waiting no timer runs; the app's stored state that can't be read is reset, that key alone, and listed.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FrameTransport } from '../src/lib/engine/frames';
import { HEARTBEAT_AFTER_MS, LIMIT_MS, PING_MS, STOPPED_ANSWERING, WORK_MS, PERSON_MS, limitFor, retryable, setLimitScale } from '../src/lib/engine/limits';
import { EngineError } from '../src/lib/protocol/types';
import type * as P from '../src/lib/protocol/types';
import { sweepStored } from '../src/lib/recover/stored';
import { liveReconnects, recoveredHere, noteRecovered, clearRecovered, whenNoted } from '../src/lib/recover/log';

class Fake extends FrameTransport {
  sent: P.RequestFrame[] = [];
  answerPings = true;
  constructor() {
    super();
    this.setStatus('open');
  }
  protected send(f: P.RequestFrame) {
    this.sent.push(f);
    if (f.method === ('engine.ping' as P.Method) && this.answerPings) queueMicrotask(() => this.receive({ id: f.id, ok: {} }));
    return true;
  }
  answer(method: string, ok: unknown = {}) {
    const f = this.sent.find((x) => x.method === method);
    this.receive({ id: f!.id, ok });
  }
  get state() {
    return this.status;
  }
  methods() {
    return this.sent.map((f) => f.method as string);
  }
}

class MemStore implements Storage {
  m = new Map<string, string>();
  get length() {
    return this.m.size;
  }
  clear() {
    this.m.clear();
  }
  getItem(k: string) {
    return this.m.has(k) ? this.m.get(k)! : null;
  }
  key(i: number) {
    return [...this.m.keys()][i] ?? null;
  }
  removeItem(k: string) {
    this.m.delete(k);
  }
  setItem(k: string, v: string) {
    this.m.set(k, String(v));
  }
}

describe('time limits', () => {
  it('most calls wait 30 s, work 10 minutes, a person 30 minutes', () => {
    expect(limitFor('thread.send')).toBe(LIMIT_MS);
    expect(limitFor('agent.envSet')).toBe(LIMIT_MS);
    expect(limitFor('health.get')).toBe(LIMIT_MS);
    expect(limitFor('agents.refresh')).toBe(WORK_MS);
    expect(limitFor('git.push')).toBe(WORK_MS);
    expect(limitFor('health.check')).toBe(WORK_MS);
    expect(limitFor('account.signin')).toBe(PERSON_MS);
    expect(limitFor('set.ask')).toBe(PERSON_MS);
    expect(limitFor('thread.send', 0.01)).toBe(300);
  });
  it('only reads are sent again', () => {
    for (const m of ['sync', 'hello', 'health.get', 'agent.jobs', 'mcp.list', 'git.state']) expect(retryable(m), m).toBe(true);
    for (const m of ['thread.send', 'agent.envSet', 'health.repair', 'backup.make', 'project.update']) expect(retryable(m), m).toBe(false);
  });
});

describe('a call that is never answered', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    setLimitScale(1);
  });

  it('ends after its limit with the reason, and a read is sent once more first', async () => {
    const e = new Fake();
    const write = e.call('agent.envSet' as P.Method, {} as never).catch((x) => x);
    await vi.advanceTimersByTimeAsync(LIMIT_MS + 10);
    const got = await write;
    expect(got).toBeInstanceOf(EngineError);
    expect((got as EngineError).code).toBe('unavailable');
    expect((got as EngineError).message).toMatch(/did not answer in 30 seconds/);
    expect(e.methods().filter((m) => m === 'agent.envSet')).toHaveLength(1);

    const read = e.call('health.get' as P.Method, {} as never).catch((x) => x);
    await vi.advanceTimersByTimeAsync(LIMIT_MS + 600);
    expect(e.methods().filter((m) => m === 'health.get')).toHaveLength(2);
    e.answer('health.get', { selfRepair: true });
    // The first one was given up on: an answer to it now finds nothing; the second's is still open.
    const second = e.sent.filter((f) => f.method === ('health.get' as P.Method))[1];
    (e as unknown as { receive(f: unknown): void }).receive({ id: second.id, ok: { selfRepair: true } });
    expect(await read).toEqual({ selfRepair: true });
  });

  it('a slow call on an engine that answers pings keeps waiting; one that answers ends it', async () => {
    const e = new Fake();
    const p = e.call('agents.refresh' as P.Method, {} as never);
    await vi.advanceTimersByTimeAsync(HEARTBEAT_AFTER_MS + 100);
    expect(e.methods()).toContain('engine.ping');
    await vi.advanceTimersByTimeAsync(60_000);
    expect(e.state).toBe('open');
    e.answer('agents.refresh');
    await expect(p).resolves.toEqual({});
  });

  it('an engine that stops answering: what waits ends with the reason, the status closes, and opens when it answers', async () => {
    const e = new Fake();
    e.answerPings = false;
    const statuses: string[] = [];
    e.onStatus((s) => statuses.push(s));
    const p = e.call('agent.envSet' as P.Method, {} as never).catch((x) => x);
    await vi.advanceTimersByTimeAsync(HEARTBEAT_AFTER_MS + PING_MS * 2 + 200);
    const got = await p;
    expect((got as EngineError).message).toBe(STOPPED_ANSWERING);
    expect(statuses).toEqual(['closed']);
    e.answerPings = true;
    await vi.advanceTimersByTimeAsync(PING_MS + 100);
    expect(statuses).toEqual(['closed', 'open']);
    // Back open and nothing waits: no timer is left running.
    await vi.advanceTimersByTimeAsync(HEARTBEAT_AFTER_MS * 2);
    expect(vi.getTimerCount()).toBe(0);
  });

  it('with nothing waiting, no timer runs', async () => {
    const e = new Fake();
    const p = e.call('thread.send' as P.Method, {} as never);
    expect(vi.getTimerCount()).toBeGreaterThan(0);
    e.answer('thread.send');
    await p;
    await vi.advanceTimersByTimeAsync(HEARTBEAT_AFTER_MS + 10);
    expect(vi.getTimerCount()).toBe(0);
    expect(e.methods()).not.toContain('engine.ping');
  });

  it('the checks can make every limit shorter', async () => {
    setLimitScale(0.01);
    const e = new Fake();
    const p = e.call('thread.send' as P.Method, {} as never).catch((x) => x);
    await vi.advanceTimersByTimeAsync(310);
    expect(await p).toBeInstanceOf(EngineError);
  });
});

describe("the app's stored state", () => {
  let store: MemStore;
  beforeEach(() => {
    store = new MemStore();
    (globalThis as unknown as { localStorage: Storage }).localStorage = store;
  });
  afterEach(() => {
    delete (globalThis as unknown as { localStorage?: Storage }).localStorage;
  });

  it('a key that cannot be read is reset, that key alone, and listed', async () => {
    store.setItem('lumen.newthread.last', '{"p1": {"agentId": "fake"}}');
    store.setItem('lumen.voice', '{"read": tru');
    store.setItem('lumen.crashes', '[null, {"at": 1}]');
    store.setItem('lumen.limitsTold.m1', 'null');
    store.setItem('lumen.crashesSeen', 'soon');
    store.setItem('lumen.theme', 'whatever');
    store.setItem('lumen-next.terminal', '{"open": {}, "h": {}}');
    const out = sweepStored(store);
    expect(out.sort()).toEqual(['lumen.crashes', 'lumen.crashesSeen', 'lumen.limitsTold.m1', 'lumen.voice']);
    expect(store.getItem('lumen.newthread.last')).not.toBeNull();
    expect(store.getItem('lumen-next.terminal')).not.toBeNull();
    expect(store.getItem('lumen.theme'), 'a plain word reads as its default itself').toBe('whatever');
    await whenNoted();
    const said = recoveredHere();
    expect(said).toHaveLength(1);
    expect(said[0].words).toMatch(/4 settings .*reset/);
  });

  it('exports only the reconnect time and duration, never arbitrary recovery text', () => {
    store.setItem('lumen.recovered', JSON.stringify([
      { at: 123, words: 'Live updates reconnected 7 s after two unanswered checks.' },
      { at: 456, words: 'Live updates reconnected 7 s after two unanswered checks. Private detail' },
      { at: 789, words: 'Another recovery' },
    ]));
    expect(liveReconnects()).toEqual([{ at: 123, seconds: 7 }]);
  });
  it('nothing to reset says nothing', async () => {
    store.setItem('lumen.voice', '{"read": true}');
    expect(sweepStored(store)).toEqual([]);
    await whenNoted();
    expect(recoveredHere()).toEqual([]);
  });

  it('the list keeps one sentence once, scrubbed, newest first', async () => {
    void noteRecovered('Settings, agents could not be drawn (at /Users/dev/x/y.ts)');
    void noteRecovered('Settings, agents could not be drawn (at /Users/dev/x/y.ts)');
    await noteRecovered('The list could not be drawn');
    const l = recoveredHere();
    expect(l.map((r) => r.words)).toEqual(['The list could not be drawn', 'Settings, agents could not be drawn (at ‹a path›)']);
    clearRecovered();
    expect(recoveredHere()).toEqual([]);
  });
});
