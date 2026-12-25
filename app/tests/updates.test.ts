// Updates (docs/UPDATES.md) in the MockEngine as the screens use them: a look that finds a build, the download by
// itself, the restart that shows what changed, the person's two settings, and a phone that may only read.
import { describe, expect, it } from 'vitest';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { check } from '../src/lib/protocol/schema';
import { UPDATE_EVENTS, UPDATE_METHODS } from '../src/lib/protocol/schema-updates';
import type * as P from '../src/lib/protocol/types';

async function engine(client = false) {
  const e = new MockEngine(world('demo'), { still: true, speed: 0.01, client });
  await e.hello({ token: 't', client: { name: 'test', version: '0' } });
  await e.sync();
  const seen: P.UpdateState[] = [];
  e.listen((f) => {
    if (f.event === 'update') {
      expect(check(UPDATE_EVENTS.update!, f.data, true)).toEqual([]);
      seen.push(f.data.update);
    }
  });
  return { e, seen };
}
const until = async (f: () => boolean) => {
  for (let i = 0; i < 200 && !f(); i++) await new Promise((r) => setTimeout(r, 5));
  expect(f()).toBe(true);
};

describe('updates in the MockEngine', () => {
  it('says the engine has updates', async () => {
    const { e } = await engine();
    const h = await e.hello({ token: 't', client: { name: 'test', version: '0' } });
    expect(h.engine.features).toContain('updates');
  });

  it('a look finds build 8, downloads it by itself, and a restart shows what changed', async () => {
    const { e, seen } = await engine();
    const s0 = await e.call('update.get', {});
    expect(check(UPDATE_METHODS['update.get']!.reply, s0, true)).toEqual([]);
    expect(s0.build).toBe(7);
    expect(s0.offer).toBeUndefined();
    const c = await e.call('update.check', {});
    expect(c.phase).toBe('checking');
    await until(() => seen.at(-1)?.phase === 'ready');
    expect(seen.map((s) => s.phase)).toEqual(['checking', 'idle', 'downloading', 'ready']);
    expect(seen.at(-1)?.offer?.build).toBe(8);
    const a = await e.call('update.apply', {});
    expect(a.phase).toBe('installing');
    await until(() => seen.at(-1)?.build === 8);
    const after = seen.at(-1)!;
    expect(after.changed).toMatchObject({ fromBuild: 7, build: 8 });
    expect(after.offer).toBeUndefined();
    const s = await e.call('update.seen', {});
    expect(s.changed).toBeUndefined();
  });

  it('with "Update Lumen by itself" off, a look finds the build and waits', async () => {
    const { e, seen } = await engine();
    await e.call('update.set', { auto: false });
    await e.call('update.check', {});
    await until(() => seen.at(-1)?.phase === 'idle' && !!seen.at(-1)?.offer);
    await new Promise((r) => setTimeout(r, 30));
    expect(seen.at(-1)?.phase).toBe('idle');
    const first = await e.call('update.set', { first: true });
    expect(first).toMatchObject({ auto: false, first: true });
  });

  it('a paired phone may request a check without changing preferences', async () => {
    const { e } = await engine(true);
    expect((await e.call('update.get', {})).build).toBe(7);
    await expect(e.call('update.set', { auto: false })).rejects.toMatchObject({ code: 'unauthorized' });
    expect((await e.call('update.check', {})).phase).toBe('checking');
  });

  it('keeps guests out of update checks', async () => {
    const e = new MockEngine(world('demo'), { still: true, client: true, guest: true });
    await e.hello({ token: 't', client: { name: 'test', version: '0' } });
    await expect(e.call('update.check', {})).rejects.toMatchObject({ code: 'unauthorized' });
  });
});
