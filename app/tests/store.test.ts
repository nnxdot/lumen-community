// The app's state against the MockEngine: lists kept in order by events, the answered row held in place, details
// only for the open thread, and the words a row is drawn with.
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { FrameEngine } from '../src/lib/engine/engine';
import type { EventFrame, Method, Params, Reply } from '../src/lib/protocol/types';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { Ordered, bucketOf, keyOf } from '../src/lib/state/buckets';
import { initials, markOf } from '../src/lib/faces';
import { subline, dot, cap } from '../src/lib/words';
import { age, duration } from '../src/lib/time';

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
async function app(data: Parameters<typeof world>[0] = 'demo', opts = { still: true, speed: 0 }) {
  const a = new App(new MockEngine(world(data), opts));
  await a.connect();
  flushSync();
  return a;
}

/** The MockEngine with its events held back a little, as a real engine's arrive in frames of their own after a reply. */
class LateEvents extends FrameEngine {
  private l = new Set<(f: EventFrame) => void>();
  constructor(readonly mock: MockEngine) {
    super();
    mock.listen((f) => setTimeout(() => this.l.forEach((x) => x(f)), 25));
  }
  protected request<M extends Method>(m: M, p: Params<M>): Promise<Reply<M>> {
    return this.mock.call(m, p);
  }
  listen(fn: (f: EventFrame) => void) {
    this.l.add(fn);
    return () => void this.l.delete(fn);
  }
  onStatus(fn: Parameters<MockEngine['onStatus']>[0]) {
    return this.mock.onStatus(fn);
  }
  close() {
    this.mock.close();
  }
}

describe('a real engine order', () => {
  it('opens a thread made by New thread although its shell comes after the reply', async () => {
    const a = new App(new LateEvents(new MockEngine(world('demo'), { still: true, speed: 0 })));
    await a.connect();
    a.startNew();
    a.newThread = { ...a.newThread!, agentId: 'claude', text: 'Go on.' };
    await a.create();
    await until(() => !!a.detail?.loaded);
    expect(a.view).toBe('thread');
    expect(a.detail?.id).toBe(a.sel);
    expect(a.shells.has(a.sel!)).toBe(true);
    a.dispose();
  });
});

describe('the inbox lists', () => {
  it('puts a stopped turn where a finished one goes, and a snoozed one away whatever the clock says', () => {
    const base = { id: 't', machineId: 'm', title: '', agentId: 'fake', access: 'plan', createdAt: 1, updatedAt: 1, run: 'idle', unread: false, done: false, queued: 0 } as const;
    // Round 13 (Sam's 2): Changed, beside the finished, until it is marked done (then Done, and Done today).
    expect(bucketOf({ ...base, attention: { kind: 'stopped', at: 1 } })).toBe('changed');
    expect(keyOf('changed', { ...base, attention: { kind: 'stopped', at: 5 } })).toBe(keyOf('changed', { ...base, attention: { kind: 'finished', at: 5 } }));
    expect(bucketOf({ ...base, done: true, attention: { kind: 'stopped', at: 1 } })).toBe('done');
    expect(bucketOf({ ...base, attention: { kind: 'none', at: 1 } })).toBe('none');
    // A snooze in the past is still a snooze until the engine clears it.
    expect(bucketOf({ ...base, snoozedUntil: 1, attention: { kind: 'finished', at: 1 } })).toBe('hidden');
  });

  it('orders ids by key, largest first, with ties by id', () => {
    const o = new Ordered();
    o.insert('b', 2);
    o.insert('a', 3);
    o.insert('c', 2);
    expect(o.ids).toEqual(['a', 'b', 'c']);
    o.remove('b', 2);
    expect(o.ids).toEqual(['a', 'c']);
  });
  it('puts threads where PROTOCOL.md says', async () => {
    const a = await app();
    expect(a.need).toEqual(['t-relay', 't-later']);
    expect(a.changed.slice(0, 2)).toEqual(['t-limits', 't-nightly']);
    expect(a.done).toContain('t-stun');
    expect(a.all.length).toBe(12);
    for (const id of a.need) expect(bucketOf(a.shells.get(id)!)).toBe('need');
    a.dispose();
  });
  it('moves one row when one shell changes, and keeps the rest of the order', async () => {
    const a = await app();
    const before = [...a.changed];
    await a.engine.threadUpdate({ id: 't-limits', done: true });
    await until(() => a.done.includes('t-limits'));
    expect(a.changed).toEqual(before.filter((x) => x !== 't-limits'));
    a.dispose();
  });
  it('holds an answered row in Needs you until the selection moves on', async () => {
    const a = await app();
    // Round 26 (Sam's 31): one list grouped by state; what needs her comes first, and the demo's pinned thread stays in
    // its own state's group further down.
    expect(a.listOrder().slice(0, 2)).toEqual(['t-relay', 't-later']);
    expect(a.listOrder()).toContain('t-undo');
    expect(a.sel).toBe('t-relay');
    a.select('t-relay');
    expect(a.sel).toBe('t-relay');
    await until(() => !!a.detail?.loaded);
    await a.allow();
    await until(() => a.shells.get('t-relay')!.attention.kind === 'working');
    expect(a.need).toContain('t-relay');
    expect(a.needCount).toBe(1);
    expect(a.answers.get('t-relay')?.text).toMatch(/^Allowed once\./);
    a.move(1);
    expect(a.need).not.toContain('t-relay');
    expect(a.changed).toContain('t-relay');
    a.dispose();
  });
  it('keeps full detail for the open thread only', async () => {
    const a = await app();
    a.select('t-relay');
    await until(() => a.detail?.id === 't-relay' && !!a.detail?.loaded);
    a.select('t-paged');
    await until(() => a.detail?.id === 't-paged' && a.detail.loaded);
    const closes = (a.engine as MockEngine).calls.filter((c) => c.method === 'thread.close');
    expect(closes.map((c) => (c.params as { id: string }).id)).toContain('t-relay');
    a.dispose();
  });
  it('streams text into the open entry only', async () => {
    const a = await app('demo', { still: false, speed: 0 });
    a.select('t-undo', 'thread');
    await until(() => a.detail?.id === 't-undo' && a.detail.loaded);
    await a.engine.threadUpdate({ id: 't-undo', access: 'fullAccess' });
    await a.send('t-undo', 'Again, please.');
    await until(() => a.shells.get('t-undo')!.run === 'idle' && a.detail!.entries.length >= 4, 5000);
    const last = a.detail!.lastAgent!;
    expect(last.text).toMatch(/tests pass/);
    a.dispose();
  });
  it('marks done with Undo', async () => {
    const a = await app();
    a.select('t-relay');
    await a.markDone('t-relay');
    await until(() => a.shells.get('t-relay')!.done);
    expect(a.sel).toBe('t-later');
    a.toast?.undo?.();
    await until(() => !a.shells.get('t-relay')!.done);
    a.dispose();
  });
});

describe('words', () => {
  it('words a row from facts', () => {
    expect(subline('request', 'Codex', { detail: 'npm test', tool: 'run' })).toBe('Codex wants to run npm test');
    expect(subline('request', 'Codex', { detail: 'src/app.ts', tool: 'edit' })).toBe('Codex wants to edit src/app.ts');
    expect(subline('request', 'Codex', { detail: 'https://x.dev', tool: 'fetch' })).toBe('Codex wants to fetch https://x.dev');
    // Without the engine's tool the row does not guess from the text.
    expect(subline('request', 'Codex', { detail: 'src/app.ts' })).toBe('Codex is waiting for you');
    expect(subline('stopped', 'Codex', { detail: 'whatever' })).toBe('Codex was stopped');
    expect(subline('question', 'Muse', { detail: 'Which?' })).toBe('Muse asks: Which?');
    expect(subline('review', 'OpenCode', { files: 14 })).toBe('OpenCode is ready for review: 14 files');
    expect(subline('working', 'Claude Code', { elapsed: '41s' })).toBe('Claude Code is working, 41s in');
    expect(subline('finished', 'X', {})).toBe('Replied.');
  });
  it('joins only parts that exist', () => {
    expect(dot('a', undefined, '', 'b', null)).toBe('a · b');
    expect(dot()).toBe('');
  });
  it('caps badges at 99+', () => expect(cap(120)).toBe('99+'));
  it('takes initials from letters only', () => {
    expect(initials('🦊 Fox')).toBe('F');
    expect(initials('Claude Code')).toBe('CC');
    expect(markOf({ mark: '', name: 'Q' })).toBe('Q');
  });
  it('writes ages and durations short', () => {
    const now = 1_000_000_000_000;
    expect(age(now - 10_000, now)).toBe('now');
    expect(age(now - 6 * 60_000, now)).toBe('6m');
    expect(age(now - 3 * 3_600_000, now)).toBe('3h');
    expect(duration(400)).toBe('0.4s');
    expect(duration(134_000)).toBe('2m 14s');
  });
});
