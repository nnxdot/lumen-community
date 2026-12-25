// Round 17 (lane compose): "Show what each reply used" (src/lib/ui/spent-pref.svelte.ts): on by default, off kept on
// this device, on again clears what was kept.
import { describe, expect, it, vi } from 'vitest';

function storage() {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k), m };
}

describe('Show what each reply used', () => {
  it('is on by default, off is kept, and on again leaves nothing kept', async () => {
    const s = storage();
    vi.stubGlobal('localStorage', s);
    vi.resetModules();
    const a = await import('../src/lib/ui/spent-pref.svelte');
    expect(a.spentPref.on).toBe(true);
    a.setSpentShown(false);
    expect(a.spentPref.on).toBe(false);
    expect(s.m.get('lumen.spent')).toBe('0');
    vi.resetModules();
    const b = await import('../src/lib/ui/spent-pref.svelte');
    expect(b.spentPref.on).toBe(false);
    b.setSpentShown(true);
    expect(s.m.has('lumen.spent')).toBe(false);
    vi.unstubAllGlobals();
  });
  it('a page with no storage shows the line', async () => {
    vi.stubGlobal('localStorage', { getItem: () => { throw new Error('no'); }, setItem: () => { throw new Error('no'); }, removeItem: () => { throw new Error('no'); } });
    vi.resetModules();
    const a = await import('../src/lib/ui/spent-pref.svelte');
    expect(a.spentPref.on).toBe(true);
    a.setSpentShown(false);
    expect(a.spentPref.on).toBe(false);
    vi.unstubAllGlobals();
  });
});
