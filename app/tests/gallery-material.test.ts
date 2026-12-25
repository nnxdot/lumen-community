import { expect, it, vi } from 'vitest';
import { material, materialFromShell, readMaterial } from '../src/lib/window/material.svelte';
import type { Shell } from '../src/lib/shell/types';

it('honours live accessibility changes without overriding the shell or the user', async () => {
  let refresh: (() => void) | undefined;
  let native: ((on: boolean) => void) | undefined;
  const media = {
    matches: true,
    addEventListener: (_: string, run: () => void) => { refresh = run; },
    removeEventListener: () => { refresh = undefined; },
  };
  vi.stubGlobal('matchMedia', () => media);
  const shell = {
    prefs: async () => ({ translucent: true, material: 'on' }),
    onMaterial: (fn: (on: boolean) => void) => { native = fn; return () => { native = undefined; }; },
  } as unknown as Shell;
  const stop = await materialFromShell(shell);
  try {
    expect(material.on).toBe(false);
    media.matches = false;
    refresh?.();
    expect(material.on).toBe(true);
    native?.(false);
    refresh?.();
    expect(material.on).toBe(false);
    readMaterial({ translucent: false, material: 'on' });
    native?.(true);
    expect(material.on).toBe(false);
  } finally {
    stop();
    readMaterial(null);
    vi.unstubAllGlobals();
  }
  expect(refresh).toBeUndefined();
  expect(native).toBeUndefined();
});
