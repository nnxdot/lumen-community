import { describe, it, expect, vi } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';

const settle = () => new Promise<void>(r => setTimeout(r, 15));
function pause() {
  let resume!: () => void;
  const promise = new Promise<void>(r => { resume = r; });
  return { promise, resume };
}

describe.each([false, true])('live thread recovery, phone=%s', client => {
  it('does not unsubscribe from a reopened thread when its first load arrives late', async () => {
    const m = new MockEngine(world('demo'), { still:true, speed:0, client });
    const app = new App(m, new URLSearchParams(), { client, demo:true });
    await app.connect();
    try {
      const id = app.all.find(x => x !== app.sel)!;
      const gate = pause();
      const open = m.threadOpen.bind(m);
      vi.spyOn(m,'threadOpen').mockImplementationOnce(async p => {
        const detail = await open(p);
        await gate.promise;
        return detail;
      });
      app.select(id,'thread');
      await settle();
      app.select(null);
      app.select(id,'thread');
      await vi.waitFor(() => expect(app.detail?.loaded).toBe(true));
      const close = vi.spyOn(m,'threadClose');
      gate.resume();
      await settle();
      expect(close).not.toHaveBeenCalledWith({id});
    } finally { app.dispose(); }
  });

  it('reopens on a second reconnect even with the previous snapshot in flight', async () => {
    const m = new MockEngine(world('demo'), { still:true, speed:0, client });
    const app = new App(m, new URLSearchParams(), {client, demo:true});
    await app.connect();
    const gate = pause();
    try {
      const sync = m.sync.bind(m);
      const snapshots = vi.spyOn(m,'sync').mockImplementationOnce(async () => {
        const snap = await sync();
        await gate.promise;
        return { ...snap, seq: 9999999, threads: [] };
      });
      m.reconnect();
      await vi.waitFor(() => expect(snapshots).toHaveBeenCalledTimes(1));
      m.reconnect();
      await settle();
      gate.resume();
      await settle();
      expect(snapshots).toHaveBeenCalledTimes(2);
      expect(app.all.length).toBeGreaterThan(0);
      expect(app.status).toBe('open');
    } finally { gate.resume(); app.dispose(); }
  });
});
