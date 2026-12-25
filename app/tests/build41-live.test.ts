import { afterEach, expect, it, vi } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import type { DeviceRelease } from '../src/lib/updates/live';
import { changeChannel, live, refresh, stopLive } from '../src/lib/updates/store.svelte';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('../src/lib/shell/invoke', () => ({ invoke }));
vi.mock('../src/lib/engine/in-tauri', () => ({ inTauri: () => true }));

function device(channel: 'stable' | 'beta', revision: number): DeviceRelease {
  return {
    channel, device: 'android-aarch64', build: 41, destination: null, enabled: true,
    view: {
      active: revision ? { revision, notes: 'Test', payload: { motion: 'linear' } } : null,
      previous: null, highest: 2, rolledBack: revision === 0,
    },
  };
}

function page() {
  const layer = { textContent: '', remove() { this.textContent = ''; } };
  vi.stubGlobal('document', { getElementById: () => layer });
  return layer;
}

afterEach(() => {
  stopLive();
  vi.unstubAllGlobals();
  invoke.mockReset();
});

it('a late poll cannot repaint a locally rolled back revision', async () => {
  const layer = page();
  invoke.mockResolvedValueOnce(device('beta', 1));
  await refresh('read');
  expect(layer.textContent).toContain('linear');
  let resolve!: (response: DeviceRelease) => void;
  invoke.mockReturnValueOnce(new Promise<DeviceRelease>((done) => { resolve = done; }));
  const pending = refresh('auto');
  invoke.mockResolvedValueOnce(device('beta', 0));
  await refresh('rollback');
  resolve(device('beta', 2));
  await pending;
  expect(live.device?.view?.rolledBack).toBe(true);
  expect(layer.textContent).toBe('');
});

it('a phone changes only its own channel and drops Beta styling immediately', async () => {
  const layer = page();
  const call = vi.fn();
  invoke.mockResolvedValueOnce(device('beta', 2));
  await refresh('read');
  invoke.mockResolvedValue(device('stable', 0));
  await changeChannel({ client: true, engine: { call } } as unknown as App, 'stable');
  expect(invoke).toHaveBeenCalledWith('shell_live', { action:'read', channel:'stable' });
  expect(call).not.toHaveBeenCalled();
  expect(live.device?.channel).toBe('stable');
  expect(layer.textContent).toBe('');
});
