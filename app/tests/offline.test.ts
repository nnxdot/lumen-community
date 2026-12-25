// REMOTE.md "When the computer is away" (round 9) through the App and the MockEngine as a phone's computer: the copy
// written while it is there and shown at the next launch before any connection; a thread opened from it; what is
// sent meanwhile waiting, then going once when the computer answers; an Allow refused away without the whole request
// on screen while a Deny waits; search from the copy; and everything gone when the computer removes the phone.
import { afterEach, describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import type { Away } from '../src/lib/offline/away.svelte';
import { clearBrowserKeep, browserKeep } from '../src/lib/offline/keep';
import { decodeCopy } from '../src/lib/offline/copy';

const until = async (f: () => boolean, ms = 3000) => {
  const t0 = Date.now();
  while (!f()) {
    if (Date.now() - t0 > ms) throw new Error('timed out');
    await new Promise((r) => setTimeout(r, 2));
  }
};
const opts = { still: true, speed: 0, client: true };
async function phone(m: MockEngine) {
  const a = new App(m, new URLSearchParams(), { client: true, machineName: 'Mac mini' });
  await a.connect();
  await until(() => !!a.away);
  flushSync();
  return a;
}
const away = (a: App) => a.away as unknown as Away;
const sends = (m: MockEngine) => m.calls.filter((c) => c.method === 'thread.send');

afterEach(() => clearBrowserKeep('client'));

/** A first run with the computer there: a thread opened, and the copy written. */
async function firstRun() {
  const m = new MockEngine(world('demo'), opts);
  const a = await phone(m);
  const id = a.all.find((x) => a.shells.get(x)?.attention.kind === 'request')!;
  a.select(id, 'thread');
  await until(() => !!a.detail?.loaded && a.detail.id === id);
  await away(a).saveNow();
  const titles = [...a.shells.values()].map((s) => s.title).sort();
  const entries = a.detail!.entries.length;
  a.dispose();
  return { id, titles, entries };
}

describe('the offline copy', () => {
  it('is written while the computer is there, bounded, and read back', async () => {
    const { id, titles } = await firstRun();
    const c = decodeCopy(await browserKeep('client', false).read('copy'), Date.now());
    expect(c).not.toBeNull();
    expect(c!.machineName).toBe('Mac mini');
    expect(c!.snap.threads.map((s) => s.title).sort()).toEqual(titles);
    // The opened thread is kept (round 23: the pinned thread now heads the list and is the one shown first, so it is
    // kept too).
    expect(c!.threads.map((k) => k.id)).toContain(id);
    expect(c!.threads.length).toBeLessThanOrEqual(2);
    // A copy last heard from 31 days ago is not read.
    expect(decodeCopy(JSON.stringify({ ...c, heard: Date.now() - 31 * 864e5 }), Date.now())).toBeNull();
  });

  it('shows at the next launch before any connection, with since when, and opens a kept thread', async () => {
    const { id, titles, entries } = await firstRun();
    const m = new MockEngine(world('demo'), { ...opts, unreachable: true });
    const a = await phone(m);
    await until(() => away(a).fromCopy);
    expect(a.status).toBe('unreachable');
    expect(away(a).offline).toBe(true);
    expect(away(a).since).toBeGreaterThan(Date.now() - 60_000);
    expect([...a.shells.values()].map((s) => s.title).sort()).toEqual(titles);
    // Nothing counts time as if it were live.
    expect(a.working).toBe(0);
    a.select(id, 'thread');
    await until(() => !!a.detail?.loaded);
    expect(a.detail!.entries.length).toBe(entries);
    // A thread that was not kept opens empty, and says so.
    const other = a.all.find((x) => x !== id)!;
    a.select(other, 'thread');
    await until(() => !!a.detail?.loaded && a.detail.id === other);
    expect(away(a).notKept.has(other)).toBe(true);
    // Search reads the copy.
    const t = a.shells.get(id)!.title.split(' ')[0];
    expect(away(a).search(t, 20)!.some((h) => h.threadId === id)).toBe(true);
    a.dispose();
  });
});

describe('the outbox through the app', () => {
  it('a message sent away waits, and goes once when the computer answers', async () => {
    const { id } = await firstRun();
    const m = new MockEngine(world('demo'), { ...opts, unreachable: true });
    const a = await phone(m);
    await until(() => away(a).fromCopy);
    expect(await a.send(id, 'written on the train')).toBe(true);
    expect(away(a).waitingIn(id).map((w) => w.text)).toEqual(['written on the train']);
    // Round 26 (lane composer, Sam's 33): the thread's waiting line over its box says it, so no toast covers that line.
    expect(a.toast?.text ?? '').not.toMatch(/Waits for Mac mini/);
    expect(sends(m)).toEqual([]);
    // Two more, in order.
    await a.send(id, 'second');
    await a.send(id, 'third');
    m.reachable = true;
    m.reconnect();
    await until(() => away(a).waitingIn(id).length === 0, 4000);
    const texts = sends(m).map((c) => (c.params as { text: string }).text);
    expect(texts).toEqual(['written on the train', 'second', 'third']);
    // Each carried a sendId of its own.
    const ids = new Set(sends(m).map((c) => (c.params as { sendId: string }).sendId));
    expect(ids.size).toBe(3);
    a.dispose();
  });

  it('away, an Allow without the whole request on screen is refused and kept nowhere; a Deny waits', async () => {
    const { id } = await firstRun();
    const m = new MockEngine(world('demo'), { ...opts, unreachable: true });
    const a = await phone(m);
    await until(() => away(a).fromCopy);
    a.select(id, 'item');
    await until(() => !!a.detail?.loaded && a.detail.id === id);
    expect(a.detail!.pending[0]?.type).toBe('request');
    await a.allow('once');
    // No page here: nothing is on screen, so nothing is allowed or kept.
    expect(a.toast?.text).toMatch(/Show all of the request to allow it/);
    expect(away(a).outbox.entries).toEqual([]);
    await a.deny();
    expect(away(a).waitingIn(id).map((w) => w.what)).toEqual(['Deny']);
    m.reachable = true;
    m.reconnect();
    await until(() => away(a).outbox.entries.length === 0, 4000);
    expect(m.calls.filter((c) => c.method === 'pending.answer').map((c) => (c.params as { decision: string }).decision)).toEqual(['deny']);
    a.dispose();
  });

  it('online, a send is one call with a sendId, and a refusal gives the words back as before', async () => {
    const m = new MockEngine(world('demo'), opts);
    const a = await phone(m);
    const id = a.all[0];
    expect(await a.send(id, 'hello there')).toBe(true);
    expect(sends(m).length).toBe(1);
    expect((sends(m)[0].params as { sendId?: string }).sendId).toMatch(/^[A-Za-z0-9_-]{22}$/);
    expect(away(a).outbox.entries).toEqual([]);
    // The same sendId again is one message (the engine's rule, in the mock).
    const p = sends(m)[0].params as Record<string, unknown>;
    await m.call('thread.send', p as never);
    const d = await m.call('thread.open', { id });
    expect(d.entries.filter((e) => e.type === 'user' && e.text === 'hello there').length + d.queue.filter((q) => q.text === 'hello there').length).toBe(1);
    a.dispose();
  });

  it('removed by the computer: the copy and the outbox are gone', async () => {
    const { id } = await firstRun();
    const m = new MockEngine(world('demo'), { ...opts, unreachable: true });
    const a = await phone(m);
    await until(() => away(a).fromCopy);
    await a.send(id, 'never goes');
    m.removeThisDevice();
    await until(() => away(a).outbox.entries.length === 0);
    const k = browserKeep('client', false);
    for (let i = 0; i < 100 && (await k.read('copy')) !== null; i++) await new Promise((r) => setTimeout(r, 5));
    expect(await k.read('copy')).toBeNull();
    expect(await k.read('outbox')).toBeNull();
    a.dispose();
  });
});
