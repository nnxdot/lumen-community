import { expect, it } from 'vitest';
import { feedback, liveCss, type DeviceRelease } from '../src/lib/updates/live';
import { check } from '../src/lib/protocol/schema';
import { UPDATE_METHODS } from '../src/lib/protocol/schema-updates';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';

it('switching one computer keeps the other on Stable and clears its own pending offer', async () => {
  const open = async () => {
    const engine = new MockEngine(world('demo'), { still: true, speed: 0.01 });
    await engine.hello({ token: 't', client: { name: 'test', version: '0' } });
    await engine.sync();
    return engine;
  };
  const a = await open();
  const b = await open();
  await a.call('update.set', { channel: 'beta' });
  await a.call('update.check', {});
  let state = await a.call('update.get', {});
  for (let n = 0; n < 100 && state.phase !== 'ready'; n++) {
    await new Promise((r) => setTimeout(r, 5));
    state = await a.call('update.get', {});
  }
  expect(state).toMatchObject({ channel:'beta', phase:'ready', offer:{ build:9 } });
  expect(await b.call('update.get', {})).toMatchObject({ channel:'stable', build:7 });
  const stable = await a.call('update.set', { channel:'stable' });
  expect(stable).toMatchObject({ channel:'stable', build:7, phase:'idle' });
  expect(stable.offer).toBeUndefined();
  await expect(a.call('update.apply', {})).rejects.toMatchObject({ code:'not-found' });
  expect(check(UPDATE_METHODS['update.set']!.params, { channel:'other' }, true)).not.toEqual([]);
});

it('rollback removes overrides, respects explicit theme choices and excludes custom styles', () => {
  const css = liveCss({ motion:'linear', accentDark:'#ABCDEF' });
  expect(css).toContain('prefers-reduced-motion:no-preference');
  expect(css).toContain(':not([data-accent])');
  expect(css).toContain('[data-mode="dark"]');
  expect(css).toContain('--color-acc:#ABCDEF');
  expect(liveCss({ motion:'url(x)', accentDark:'#ffffff;display:none' })).toBe('');
  expect(liveCss()).toBe('');
});

it('feedback freezes only the reviewed local device fields', () => {
  const device: DeviceRelease = {
    channel:'beta', device:'ios-aarch64', build:41, destination:null, enabled:true,
    view:{ active:{ revision:3, notes:'private', payload:{} }, previous:null, highest:4, rolledBack:true },
  };
  const result = feedback(device, ' Test ');
  device.view = null;
  expect(result).toEqual({ device:'ios-aarch64', channel:'beta', build:41, revision:3, message:'Test' });
  expect(feedback(device, ' ')).toBeNull();
  expect(feedback({ ...device, channel:'stable' }, 'test')).toBeNull();
});
