// Round 27, lane motion: the pure parts of the theme change's pixels (item 80) and of dictation's fading words (84).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { cellOrder, cellPath } from '../src/lib/theme-motion';
import { parts, shared, VEIL_MS } from '../src/lib/voice/veil';

const LIB = path.resolve(__dirname, '../src/lib');
const read = (f: string) => fs.readFileSync(path.join(LIB, f), 'utf8');

describe('item 80: the pixel dissolve', () => {
  it('starts near the press and covers every cell once', () => {
    const o = cellOrder({ x: 0, y: 0 }, 120, 60, 12);
    expect(o.length).toBe(10 * 5);
    expect(new Set(o.map(([i, j]) => `${i},${j}`)).size).toBe(50);
    const first = o.slice(0, 10).reduce((n, [i, j]) => n + i + j, 0);
    const last = o.slice(-10).reduce((n, [i, j]) => n + i + j, 0);
    expect(first).toBeLessThan(last);
  });
  it('joins the cells of a row into one rectangle', () => {
    const o = cellOrder({ x: 0, y: 0 }, 48, 12, 12);
    expect(cellPath(o, 0, 4, 1, 12)).toBe('');
    expect(cellPath(o, 4, 4, 1, 12)).toBe('M0 0h48v12h-48z');
    expect(cellPath(o, 99, 4, 1, 12)).toBe('M0 0h48v12h-48z');
  });
});

describe('item 84: words fading in', () => {
  it('finds where the new words start', () => {
    expect(shared('Fix the', 'Fix the sign')).toBe(7);
    expect(shared('Fix the sig', 'Fix the sign')).toBe(11);
    expect(shared('', 'Hello')).toBe(0);
  });
  it('fades only what came, and lets go of what has faded', () => {
    let p = parts([], 7, 12, 1000);
    expect(p).toEqual([{ start: 7, end: 12, at: 1000 }]);
    // The live word changed its last letters: the part before them keeps fading, the new letters start their own.
    p = parts(p, 10, 13, 1100);
    expect(p).toEqual([{ start: 7, end: 10, at: 1000 }, { start: 10, end: 13, at: 1100 }]);
    p = parts(p, 13, 13, 1000 + VEIL_MS + 1);
    expect(p).toEqual([{ start: 10, end: 13, at: 1100 }]);
  });
});

describe('item 86: the head says no agent', () => {
  it("has no agent's name on its second line", () => {
    const s = read('screens/DetailHead.svelte');
    expect(s).not.toMatch(/c26a/);
    expect(s).not.toMatch(/class="c26s">[^\n]*agentName/);
  });
});

describe('items 80, 83, 84: motion has its quiet path', () => {
  it('honours reduced motion and Effects off in each new stylesheet', () => {
    for (const f of ['styles/theme-motion.css', 'screens/bar/pane-motion.css']) {
      const s = read(f);
      expect(s, f).toMatch(/prefers-reduced-motion|data-theme-vt|data-pm/);
    }
    const pane = read('screens/bar/pane-motion.css');
    expect(pane).toMatch(/prefers-reduced-motion: reduce/);
    expect(pane).toMatch(/data-effects='off'/);
    const voice = read('voice/voice.css');
    expect(voice).toMatch(/data-effects='off'\] \.vdg/);
    const motion = read('theme-motion.ts');
    expect(motion).toMatch(/prefers-reduced-motion: reduce/);
    expect(motion).toMatch(/data-effects/);
  });
});
