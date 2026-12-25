// Round 16 (lane background, docs/reports/R16-BACKGROUND.md): the dither background's pure parts. The kept choice
// reads back what was kept and None for anything else; the dither is two inks only, covers a field of d with about d
// of its cells (Bayer 8x8), none at 0 and all at 1; each scene's field stays within 0..1; and the layers' stylesheet
// keeps the drawing's numbers.
import { beforeEach, describe, expect, it } from 'vitest';
import fs from 'node:fs';

class FakeImageData {
  data: Uint8ClampedArray;
  constructor(public width: number, public height: number) {
    this.data = new Uint8ClampedArray(width * height * 4);
  }
}
(globalThis as unknown as { ImageData: unknown }).ImageData = FakeImageData;
const store = new Map<string, string>();
(globalThis as unknown as { localStorage: unknown }).localStorage = { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) };

const { readDots, writeDots, DOTS_KEY } = await import('../src/lib/dots/prefs');
const { dither, FIELDS, BAYER8 } = await import('../src/lib/dots/scenes');

describe('the kept choice', () => {
  beforeEach(() => store.clear());
  it('is None, Quiet and the accent when nothing is kept', () => expect(readDots()).toEqual({ scene: 'none', strength: 'quiet', ink: 'acc', style: 'lake' }));
  it('ignores both retired Landscape preferences and keeps other choices', () => {
    store.set('lumen.motion.landscape', '1');
    expect(readDots().scene).toBe('none');
    store.set(DOTS_KEY, JSON.stringify({ scene: 'own' }));
    expect(readDots().scene).toBe('own');
    writeDots({ ...readDots(), scene: 'none' });
    expect(readDots().scene).toBe('none');
    store.set(DOTS_KEY, JSON.stringify({ scene: 'landscape' }));
    expect(readDots().scene).toBe('none');
  });
  it('reads back what was kept', () => {
    writeDots({ scene: 'lake', strength: 'clear', ink: 'sw-plum', style: 'lake' });
    expect(readDots()).toEqual({ scene: 'lake', strength: 'clear', ink: 'sw-plum', style: 'lake' });
    // Round 17: a picture's style is kept with it.
    writeDots({ scene: 'own', strength: 'quiet', ink: 'acc', style: 'translucent' });
    expect(readDots()).toEqual({ scene: 'own', strength: 'quiet', ink: 'acc', style: 'translucent' });
  });
  it('keeps nothing for the default', () => {
    writeDots({ scene: 'none', strength: 'quiet', ink: 'acc', style: 'lake' });
    expect(store.has(DOTS_KEY)).toBe(false);
  });
  it('takes nothing it does not know', () => {
    store.set(DOTS_KEY, JSON.stringify({ scene: 'https://example.com/a.png', strength: 'loud', ink: 'url(x)' }));
    expect(readDots()).toEqual({ scene: 'none', strength: 'quiet', ink: 'acc', style: 'lake' });
    store.set(DOTS_KEY, '{not json');
    expect(readDots().scene).toBe('none');
  });
});

describe('the dither', () => {
  const ink = [10, 20, 30] as const;
  const paper = [240, 230, 220] as const;
  const share = (d: number) => {
    const im = dither(64, 64, () => d, ink, paper) as unknown as FakeImageData;
    let on = 0;
    const seen = new Set<string>();
    for (let i = 0; i < im.data.length; i += 4) {
      seen.add(`${im.data[i]},${im.data[i + 1]},${im.data[i + 2]},${im.data[i + 3]}`);
      if (im.data[i] === 10) on++;
    }
    return { on: on / (64 * 64), seen };
  };
  it('is the Bayer 8x8 matrix, each step once', () => expect([...BAYER8].sort((a, b) => a - b)).toEqual(Array.from({ length: 64 }, (_, i) => i)));
  it('draws in two inks only, opaque', () => expect([...share(0.5).seen].sort()).toEqual(['10,20,30,255', '240,230,220,255']));
  it('covers about d of its cells', () => {
    for (const d of [0, 0.125, 0.25, 0.5, 0.75, 1]) expect(share(d).on).toBeCloseTo(d, 2);
  });
  it('keeps every scene within 0..1', () => {
    for (const f of Object.values(FIELDS))
      for (let u = 0; u <= 1; u += 0.05)
        for (let v = 0; v <= 1; v += 0.05) {
          const d = f(u, v);
          expect(d).toBeGreaterThanOrEqual(0);
          expect(d).toBeLessThanOrEqual(1);
        }
  });
});

describe('the layers', () => {
  const css = fs.readFileSync(new URL('../src/lib/dots/dots.css', import.meta.url), 'utf8');
  const block = (sel: string) => css.slice(css.indexOf(sel + ' {'), css.indexOf('}', css.indexOf(sel + ' {')));
  it("keep the drawing's numbers for the veil and the second layer", () => {
    expect(block(":root[data-dots='quiet']")).toMatch(/--dots-v: 80%;\s*--dots-vl: 84%;\s*--dots-l: 60%/);
    expect(block(":root[data-dots='clear']")).toMatch(/--dots-v: 64%;\s*--dots-vl: 68%;\s*--dots-l: 66%/);
    expect(block(":root[data-dots='quiet']:is([data-theme='dark'], [data-mode='dark'])")).toMatch(/--dots-v: 70%;\s*--dots-vl: 74%;\s*--dots-l: 62%/);
    expect(block(":root[data-dots='clear']:is([data-theme='dark'], [data-mode='dark'])")).toMatch(/--dots-v: 56%;\s*--dots-vl: 60%;\s*--dots-l: 66%/);
  });
  it('loads nothing from anywhere', () => expect(css).not.toMatch(/url\(|@import/));
});
