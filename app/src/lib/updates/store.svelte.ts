import type { App } from '../state/app.svelte';
import type { UpdateChannel } from '../protocol/types';
import { inTauri } from '../engine/in-tauri';
import { invoke } from '../shell/invoke';
import { checkNow, ups } from '../state/updates.svelte';
import { liveCss, type DeviceRelease } from './live';

export const live = $state<{ device: DeviceRelease | null; checking: boolean; error: string }>({
  device: null, checking: false, error: '',
});

let generation = 0;

function paint(device: DeviceRelease | null) {
  live.device = device;
  const css = liveCss(device?.view?.active?.payload);
  const style = document.getElementById('lumen-live');
  if (!css) return style?.remove();
  const layer = style ?? document.createElement('style');
  layer.id = 'lumen-live';
  layer.textContent = css;
  if (!style) document.head.appendChild(layer);
}

export async function refresh(action: 'read' | 'auto' | 'check' | 'rollback', channel?: UpdateChannel) {
  if (!inTauri()) return;
  const id = ++generation;
  live.checking = action === 'check' || action === 'auto';
  live.error = '';
  try {
    const result = await invoke<DeviceRelease>('shell_live', { action, channel: channel ?? null });
    if (id !== generation) return;
    if (action === 'rollback' && live.device?.channel === result.channel) result.release = live.device.release;
    paint(result);
  } catch (e) {
    if (id !== generation) return;
    live.error = typeof e === 'string' ? e : 'Could not read live updates.';
  } finally {
    if (id === generation) live.checking = false;
  }
}

export function stopLive() {
  generation++;
  live.checking = false;
  paint(null);
}

export async function changeChannel(app: App, channel: UpdateChannel) {
  if (app.client) {
    // A phone's engine belongs to a different computer. Never write its preferences.
    await refresh('read', channel);
    if (live.device?.channel !== channel) throw new Error(live.error || 'Could not change channels.');
  } else {
    const store = ups(app);
    const state = await app.engine.call('update.set', { channel });
    if (state.channel !== channel) throw new Error('This engine cannot change channels.');
    store.s = state;
    store.waiting = false;
    if (live.device?.channel !== channel) paint(null);
    await refresh('read');
    if (state.setUp && state.auto) void checkNow(app);
  }
  if (live.device?.enabled) void refresh('auto');
}
