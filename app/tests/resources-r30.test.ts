import { visibleInterval } from '../src/lib/ui/visible-interval';
import { expect, it, vi } from 'vitest';
import { TextCache } from '../src/lib/text-cache';
import { COPY_MOST, encodeCopy, keepThread, type Copy } from '../src/lib/offline/copy';
import { ThreadView } from '../src/lib/state/thread.svelte';
import { ThreadKeep, THREAD_TAIL } from '../src/lib/state/thread-keep';
import { App } from '../src/lib/state/app.svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import type { AgentEntry, ThreadDetail, ThreadShell } from '../src/lib/protocol/types';

it('bounds render results by weight and count, bypassing one very large paste', () => {
  const c = new TextCache<number>(5, 100);
  for (let i = 0; i < 5; i++) c.set(String(i), i, 21);
  expect(c.get('0')).toBeUndefined();
  c.set('huge', 10, 50);
  expect(c.get('huge')).toBeUndefined();
  expect(c.get('1')).toBe(1);
  c.set('1', 7, 1);
  c.set('small', 0, 1);
  c.set('tiny', 0, 1);
  expect(c.get('1')).toBe(7);
  expect(c.get('2')).toBeUndefined();
});

const shell = { id: 't' } as ThreadShell;
const user = (i: number, text = 'hello') => ({ type: 'user' as const, id: String(i), text, at: i });

it('drops older rows before serialization and isolates kept messages from future edits', () => {
  const entries = Array.from({ length: 101 }, (_, i) => user(i));
  Object.defineProperty(entries[0], 'text', { get: () => { throw Error('read past offline window'); } });
  const [saved] = keepThread([], 't', { shell, entries, queue: [], pending: [] }, 1);
  entries[1].text = 'changed';
  expect(saved.d.entries).toHaveLength(100);
  expect(saved.d.entries[0]).toMatchObject({ id: '1', text: 'hello' });
  expect(saved.d.more).toBe(true);
});

it('keeps the newest history within the UTF-8 budget without changing the snapshot', () => {
  const base = { shell, entries: [user(0, '漢'.repeat(800000))], queue: [], pending: [] };
  const threads = ['new', 'old'].map(id => ({ id, at: 1, d: base }));
  const snap: Copy['snap'] = {
    seq: 1, usage: [], threads: [shell], agents: [], projects: [], machines: [],
    engine: { version: 'test', machineId: 'm', protocol: 1, features: [] },
  };
  const copy: Copy = { threads, snap, machineName: 'brackets ]}', v: 1, at: 2, heard: 1 };
  const json = encodeCopy(copy);
  expect(new TextEncoder().encode(json).length).toBeLessThanOrEqual(COPY_MOST);
  expect(JSON.parse(json)).toEqual({ ...copy, threads: threads.slice(0, 1) });
  expect(keepThread([threads[1]], 'new', base, 2).map(t => t.id)).toEqual(['new']);
  expect(threads).toHaveLength(2);
});

it('releases heavy history from a closed view but keeps its newest messages and cursor', () => {
  const v = new ThreadView({} as App, 't');
  const steps = Array.from({ length: 100 }, (_, i) => ({ id: String(i), kind: 'run', state: 'ok', startedAt: i }));
  const entries = Array.from({ length: 80 }, (_, i) => ({ ...user(i), type: 'agent', agentId: 'a', state: 'done', steps })) as AgentEntry[];
  v.load({ shell, entries, queue: [], pending: [] } as ThreadDetail);
  const cache = new ThreadKeep();
  cache.put(v);
  expect(cache.take('t')?.entries.map(e => e.id)).toEqual(entries.slice(-THREAD_TAIL).map(e => e.id));
  expect(v.more).toBe(true);
});

it('does not tick the entire app on every status change in a burst', async () => {
  const app = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
  await app.connect();
  try {
    const tick = vi.spyOn(app, 'tickClock');
    const current = [...app.shells.values()][0];
    const receiver = app as unknown as { seq: number; onEvent: (e: unknown) => void };
    for (let i = 0; i < 100; i++) receiver.onEvent({ event: 'shell', seq: receiver.seq + 1, data: { thread: { ...current, updatedAt: i } } });
    expect(tick).not.toHaveBeenCalled();
    expect(app.shells.get(current.id)?.updatedAt).toBe(99);
  } finally {
    app.dispose();
  }
});

it('pauses visual polling while hidden and catches up once on return', () => {
  vi.useFakeTimers();
  const page = Object.assign(new EventTarget(), { hidden: false });
  vi.stubGlobal('document', page);
  const refresh = vi.fn();
  const stop = visibleInterval(refresh, 1000);
  const hide = (hidden: boolean) => {
    page.hidden = hidden;
    page.dispatchEvent(new Event('visibilitychange'));
  };
  try {
    vi.advanceTimersByTime(500);
    hide(true);
    vi.advanceTimersByTime(200);
    hide(false);
    expect(refresh).not.toHaveBeenCalled();
    vi.advanceTimersByTime(300);
    expect(refresh).toHaveBeenCalledTimes(1);
    hide(true);
    expect(vi.getTimerCount()).toBe(0);
    vi.advanceTimersByTime(25_000);
    expect(refresh).toHaveBeenCalledTimes(1);
    hide(false);
    expect(refresh).toHaveBeenCalledTimes(2);
    vi.advanceTimersByTime(1000);
    expect(refresh).toHaveBeenCalledTimes(3);
    stop();
    hide(true);
    hide(false);
    vi.advanceTimersByTime(1000);
    expect(refresh).toHaveBeenCalledTimes(3);
    expect(vi.getTimerCount()).toBe(0);
  } finally {
    stop();
    vi.unstubAllGlobals();
    vi.useRealTimers();
  }
});
