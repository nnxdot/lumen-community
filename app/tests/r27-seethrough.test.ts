// Round 27, lane look (Sam's 70): See-through is the normal look on a light blur (r27-notes/18-see-through-4.html,
// "1. A light blur"). The lift after the blur is CSS's saturate, contrast and brightness; the grounds are the drawing's.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

// The painter keeps its handle for the checkers on `window` when it loads; these tests have no page.
(globalThis as { window?: unknown }).window ??= globalThis;
const { BLUR, lift } = await import('../src/lib/dots/paint');

const css = fs.readFileSync(path.join(__dirname, '../src/lib/dots/dots.css'), 'utf8');
const part = css.slice(css.indexOf("See-through (round 27, Sam's 70)"));
const px = (r: number, g: number, b: number, dark: boolean) => {
  const d = new Uint8ClampedArray([r, g, b, 255]);
  lift(d, dark);
  return [...d.slice(0, 3)];
};

describe("70: the picture's blur and lift", () => {
  it('blurs 10 px', () => expect(BLUR).toBe(10));
  it('in light, the darkest the blur can be is 40% grey, so no word is over a dark patch', () => {
    expect(px(0, 0, 0, false)).toEqual([102, 102, 102]);
    expect(px(255, 255, 255, false)).toEqual([255, 255, 255]);
    // A saturated colour is lifted channel by channel, as the CSS filter chain does.
    expect(Math.min(...px(0, 0, 255, false))).toBeGreaterThanOrEqual(102);
  });
  it('in dark, the lightest it can be is under 47% grey', () => {
    expect(px(0, 0, 0, true)).toEqual([21, 21, 21]);
    expect(px(255, 255, 255, true)).toEqual([119, 119, 119]);
    expect(Math.max(...px(255, 255, 0, true))).toBeLessThanOrEqual(119);
  });
});

describe('70: the normal look over it', () => {
  it("the list's and the page's grounds let the blur through at the drawing's weights", () => {
    expect(part).toMatch(/--dots-vl: 60%;\s+--dots-v: 66%;/);
    expect(part).toMatch(/--dots-vl: 58%;\s+--dots-v: 62%;/);
  });
  it('no second layer: the cards under rows, bands and the conversation are gone', () => {
    expect(part).toContain('content: none;');
    expect(part).toMatch(/\.vl \{\s+background: none;/);
  });
  it("the stronger words come from the theme's own tokens, on the body", () => {
    expect(part).toContain('--dots-m1: var(--color-m1);');
    expect(part).toContain("body {\n  --color-m1: color-mix(in srgb, var(--dots-m1), var(--dots-tx) var(--dots-m1w));");
    expect(part).toContain('--color-m2: var(--dots-m1);');
    // Only tokens: no colour of its own outside the comments.
    const rules = part.replace(/\/\*[\s\S]*?\*\//g, '');
    expect(rules).not.toMatch(/#[0-9a-f]{3,8}\b|\brgba?\(|hsla?\(/i);
  });
  it("every token the app writes words in on the list or the page is made stronger, the work colour too", () => {
    const src = fs.readFileSync(path.join(__dirname, '../src/lib/dots/paint.ts'), 'utf8');
    const words = src.slice(src.indexOf('const WORDS'), src.indexOf('function has('));
    for (const t of ['m1', 'm2', 'green', 'amber', 'red', 'blue', 'ask', 'bot', 'needtx', 'chgtx', 'edited', 'lv-plan', 'acc-tx', 'work'])
      expect(words).toContain(`'${t}'`);
    // A word the theme draws under 4.5:1 keeps what it has (Phosphor's light work colour), never less.
    expect(src).toContain('const aim = plain >= 4.5 ? want : plain;');
  });
  it("an agent's name keeps its own colour; its paint is mixed toward the text by the painter's weight", () => {
    expect(part).toContain('-webkit-text-fill-color: color-mix(in srgb, currentColor, var(--color-tx) var(--dots-nw, 40%));');
    expect(part).not.toContain('filter: brightness');
  });
});
