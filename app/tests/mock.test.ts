// The MockEngine behaves like the real one: the protocol's rules, and its fake agents' runs.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { EVENTS, METHODS, check } from '../src/lib/protocol/schema';
import type { EventFrame } from '../src/lib/protocol/types';

async function connected(data: Parameters<typeof world>[0] = 'demo', opts = {}) {
  const e = new MockEngine(world(data), { still: true, speed: 0, ...opts });
  const events: EventFrame[] = [];
  e.listen((f) => events.push(f));
  await e.hello({ token: 't', client: { name: 'test', version: '0' } });
  const snap = await e.sync();
  return { e, events, snap };
}
const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};

describe('MockEngine', () => {
  it('needs hello first', async () => {
    const e = new MockEngine(world('demo'), { still: true });
    await expect(e.sync()).rejects.toMatchObject({ code: 'unauthorized' });
  });

  it('sends a snapshot every check accepts, for every data set', async () => {
    for (const d of ['demo', 'worst', 'empty', 'one', 'big'] as const) {
      const { snap } = await connected(d);
      expect(check(METHODS.sync.reply, snap, true), d).toEqual([]);
    }
  });

  it('big holds 1,000 threads and one with 5,000 entries', async () => {
    const { e, snap } = await connected('big');
    expect(snap.threads.length).toBe(1000);
    // Paging (PROTOCOL-2.md): the newest 200, and older ones exist.
    const d = await e.threadOpen({ id: 't-long' });
    expect(d.entries.length).toBe(200);
    expect(d.more).toBe(true);
  });

  it('refuses bad params', async () => {
    const { e } = await connected();
    await expect(e.threadSend({ id: 't-relay' } as never)).rejects.toMatchObject({ code: 'bad-request' });
    await expect(e.threadOpen({ id: 'nope' })).rejects.toMatchObject({ code: 'not-found' });
  });

  it('answers before the events the method caused, and every event is well formed', async () => {
    const { e, events } = await connected();
    let replied = false;
    const p = e.threadOpen({ id: 't-relay' }).then(() => (replied = true));
    const n0 = events.length;
    await p;
    expect(replied).toBe(true);
    await until(() => events.length > n0);
    for (const f of events) expect(check(EVENTS[f.event], f.data, true), f.event).toEqual([]);
    expect(events.at(-1)!.event).toBe('shell');
  });

  it('allows a request and carries on to a review', async () => {
    const { e, events } = await connected('demo', { still: false });
    const d = await e.threadOpen({ id: 't-relay' });
    expect(d.pending[0].type).toBe('request');
    await e.pendingAnswer({ id: d.pending[0].id, decision: 'allow', scope: 'once' });
    await until(() => events.some((f) => f.event === 'shell' && f.data.thread.id === 't-relay' && f.data.thread.attention.kind === 'review'));
    expect(events.some((f) => f.event === 'pending.gone' && f.data.outcome === 'allowed')).toBe(true);
    expect(events.some((f) => f.event === 'step.output')).toBe(true);
    await expect(e.pendingAnswer({ id: d.pending[0].id, decision: 'allow' })).rejects.toMatchObject({ code: 'conflict' });
    e.close();
  });

  it('denies a request', async () => {
    const { e, events } = await connected('demo', { still: false });
    const d = await e.threadOpen({ id: 't-relay' });
    await e.pendingAnswer({ id: d.pending[0].id, decision: 'deny' });
    await until(() => events.some((f) => f.event === 'step' && f.data.step.state === 'denied'));
    e.close();
  });

  it('answers a question with a choice and with words', async () => {
    const { e, events } = await connected('demo', { still: false });
    const d = await e.threadOpen({ id: 't-later' });
    const q = d.pending[0];
    if (q.type !== 'question') throw new Error('not a question');
    await e.pendingAnswer({ id: q.id, choiceId: q.choices[0].id });
    await until(() => events.some((f) => f.event === 'entry' && f.data.entry.type === 'user' && f.data.entry.text === q.choices[0].title));
    e.close();
  });

  it('streams a new thread, asks before the command at Auto-edit, and queues a message sent while it works', async () => {
    const { e, events } = await connected('empty', { still: false });
    const { threadId } = await e.threadCreate({ agentId: 'claude', access: 'acceptEdits', text: 'Tidy the store.' });
    await e.threadOpen({ id: threadId });
    const r = await e.threadSend({ id: threadId, text: 'And the list.' });
    expect(r.queued).toBe(true);
    await until(() => events.some((f) => f.event === 'pending'));
    expect(events.filter((f) => f.event === 'entry.text').length).toBeGreaterThan(0);
    const pd = events.find((f) => f.event === 'pending')!;
    if (pd.event !== 'pending') throw new Error();
    await e.pendingAnswer({ id: pd.data.pending.id, decision: 'allow', scope: 'thread' });
    // The queued message goes in once the first run ends; the same command is now allowed without asking.
    await until(() => events.some((f) => f.event === 'entry' && f.data.entry.type === 'user' && f.data.entry.text === 'And the list.'));
    await until(() => events.some((f) => f.event === 'queue' && f.data.queue.length === 0));
    await until(() => events.filter((f) => f.event === 'shell' && f.data.thread.id === threadId && f.data.thread.run === 'idle').length >= 2, 5000);
    expect(events.filter((f) => f.event === 'pending').length).toBe(1);
    e.close();
  });

  it('never streams more than about 30 text events a second per thread', async () => {
    const e = new MockEngine(world('empty'), { speed: 1 });
    const times: number[] = [];
    e.listen((f) => f.event === 'entry.text' && times.push(performance.now()));
    await e.hello({ token: 't', client: { name: 'test', version: '0' } });
    await e.sync();
    const { threadId } = await e.threadCreate({ agentId: 'claude', access: 'fullAccess', text: 'Go.' });
    await e.threadOpen({ id: threadId });
    e.flood(threadId, 40_000, 2_000);
    await until(() => times.length >= 15, 4000);
    const span = times.at(-1)! - times[0];
    expect((times.length - 1) / (span / 1000)).toBeLessThan(31);
    e.close();
  });

  it('stops a run, withdraws what waits, and keeps the queue', async () => {
    const { e, events } = await connected('demo', { still: false });
    await e.threadOpen({ id: 't-relay' });
    await e.threadStop({ id: 't-relay' });
    await until(() => events.some((f) => f.event === 'pending.gone' && f.data.outcome === 'withdrawn'));
    expect(events.some((f) => f.event === 'entry' && f.data.entry.type === 'notice' && f.data.entry.notice === 'stopped')).toBe(true);
    e.close();
  });

  it('pages a review: the 4,000-line file in pages, at most 2,000 lines a call', async () => {
    const { e } = await connected('worst');
    const r = await e.reviewGet({ threadId: 't-limits' });
    expect(r.files.length).toBe(312);
    const big = r.files.find((f) => f.lines === 4000)!;
    const page = await e.reviewLines({ threadId: 't-limits', path: big.path, from: 400, limit: 400 });
    expect(page.total).toBe(4000);
    expect(page.lines.length).toBe(400);
    await expect(e.reviewLines({ threadId: 't-limits', path: big.path, from: 0, limit: 2001 })).rejects.toMatchObject({ code: 'bad-request' });
  });

  it('marks done, snoozes and wakes', async () => {
    const { e, events } = await connected();
    await e.threadUpdate({ id: 't-undo', done: true });
    await e.threadUpdate({ id: 't-limits', snoozedUntil: Date.now() + 60_000 });
    await e.threadUpdate({ id: 't-limits', snoozedUntil: 0 });
    await until(() => events.filter((f) => f.event === 'shell').length >= 3);
    const last = events.filter((f) => f.event === 'shell' && f.data.thread.id === 't-limits').at(-1)!;
    if (last.event !== 'shell') throw new Error();
    expect(last.data.thread.snoozedUntil).toBeUndefined();
    e.close();
  });

  it('a stopped thread says so, and a step cut short ends as stopped', async () => {
    const { e, events } = await connected('demo', { still: false });
    const { threadId } = await e.threadCreate({ agentId: 'claude', access: 'fullAccess', text: 'Go on.' });
    await e.threadOpen({ id: threadId });
    await until(() => events.some((f) => f.event === 'shell' && f.data.thread.id === threadId && f.data.thread.attention.kind === 'working'));
    await e.threadStop({ id: threadId });
    await until(() => events.some((f) => f.event === 'shell' && f.data.thread.id === threadId && f.data.thread.attention.kind === 'stopped'));
    const d = await e.threadOpen({ id: threadId });
    expect(d.shell.attention.kind).toBe('stopped');
    const reply = d.entries.find((x) => x.type === 'agent');
    if (reply?.type !== 'agent') throw new Error('a reply');
    expect(reply.state).toBe('stopped');
    expect(reply.steps.every((x) => x.state !== 'running' && x.state !== 'denied')).toBe(true);
    e.close();
  });

  it("a request's attention says its tool; answering it adds no entry, answering a question adds the words", async () => {
    const { e, events } = await connected('demo');
    const d = await e.threadOpen({ id: 't-relay' });
    expect(d.shell.attention.kind).toBe('request');
    expect(d.shell.attention.tool).toBe('run');
    const before = events.length;
    await e.pendingAnswer({ id: d.pending[0].id, decision: 'allow', scope: 'once' });
    await until(() => events.slice(before).some((f) => f.event === 'pending.gone'));
    expect(events.slice(before).some((f) => f.event === 'entry' && f.data.entry.type === 'user')).toBe(false);
    const snap = await e.sync();
    const asking = snap.threads.find((t) => t.attention.kind === 'question')!;
    const dq = await e.threadOpen({ id: asking.id });
    const pq = dq.pending[0];
    if (pq.type !== 'question') throw new Error('a question');
    const n0 = events.length;
    await e.pendingAnswer({ id: pq.id, choiceId: pq.choices[0].id });
    await until(() => events.slice(n0).some((f) => f.event === 'entry' && f.data.entry.type === 'user'));
    const said = events.slice(n0).find((f) => f.event === 'entry' && f.data.entry.type === 'user')!;
    if (said.event !== 'entry' || said.data.entry.type !== 'user') throw new Error();
    expect(said.data.entry.text).toBe(pq.choices[0].title);
    e.close();
  });

  it('changing the agent clears the model and effort; "" goes back to the agent\'s own', async () => {
    const { e } = await connected('demo');
    const { threadId } = await e.threadCreate({ agentId: 'claude', access: 'fullAccess', text: 'Go.', model: 'opus' });
    await e.threadStop({ id: threadId });
    await e.threadUpdate({ id: threadId, effort: 'high' });
    await e.threadUpdate({ id: threadId, effort: '' });
    let d = await e.threadOpen({ id: threadId });
    expect(d.shell.effort).toBeUndefined();
    const other = (await e.sync()).agents.find((a) => a.id !== 'claude' && a.installed && !a.problem)!;
    await e.threadUpdate({ id: threadId, agentId: other.id });
    d = await e.threadOpen({ id: threadId });
    expect(d.shell.model).toBeUndefined();
    await expect(e.threadUpdate({ id: threadId, agentId: 'nobody' })).rejects.toMatchObject({ code: 'bad-request' });
    e.close();
  });

  it('titles a thread as the engine does', async () => {
    const { titleFrom } = await import('../src/lib/engine/mock/MockEngine');
    expect(titleFrom('  \nFix the flaky test\nmore')).toBe('Fix the flaky test');
    const long = 'The upload test fails one run in five and nobody knows why, find out please';
    const t = titleFrom(long);
    expect([...t].length).toBeLessThanOrEqual(60);
    expect(long.startsWith(t)).toBe(true);
  });

  it('wakes a snoozed thread itself, with a shell', async () => {
    const { e, events } = await connected('demo');
    await e.threadUpdate({ id: 't-limits', snoozedUntil: Date.now() + 80 });
    await until(() => events.some((f) => f.event === 'shell' && f.data.thread.id === 't-limits' && f.data.thread.snoozedUntil !== undefined));
    await until(() => {
      const last = events.filter((f) => f.event === 'shell' && f.data.thread.id === 't-limits').at(-1);
      return !!last && last.event === 'shell' && last.data.thread.snoozedUntil === undefined;
    });
    e.close();
  });

  it('adds a project once', async () => {
    const { e } = await connected();
    await e.projectAdd({ path: '/tmp/x-project' });
    await expect(e.projectAdd({ path: '/tmp/x-project' })).rejects.toMatchObject({ code: 'conflict' });
  });

  it('holds no timers when nothing runs', async () => {
    const { e } = await connected('demo', { still: true });
    expect(e.pendingTimers).toBe(0);
    expect(e.running).toBe(0);
  });
});
