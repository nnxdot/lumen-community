// Round 5, lane p2 (POLISH.md 70, 71, 79): the beam's colour, the pill's words, and what the first paint puts on the
// root. Round 14 (lane solar, the comet): a working beam is one colour, the working agent's, where it was the oil's.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { ACCENTS, ACCENT_COLOUR } from '../src/lib/accent';
import { WE } from '../src/lib/words-effects';

const css = fs.readFileSync(path.join(__dirname, '../src/lib/styles/effects.css'), 'utf8');
describe('the beam (70)', () => {
  // Round 14 (lane solar, the comet): one colour, the agent's (--beam-c, set by Beam.svelte), its head in it and its tail
  // fading to nothing; no ramp of the oil's is left (it was the accent, then the ramp's film, pale step and glint).
  it('is one colour, the working agent\'s, with the working teal where none is given', () => {
    const turn = css.match(/\.bms \{[^}]*\}/)?.[0] ?? '';
    expect(turn).toMatch(/var\(--beam-c, var\(--color-acc-tx\)\) 357deg/);
    expect(css).not.toMatch(/--beam-[abfg]:/);
    expect(css).not.toMatch(/rgb\(var\(--beam-[abfg]\)/);
  });
  // Round 23 (lane motion): the shimmer of 77 too (a window and a copy of the words, each by transform).
  it('moves only by transform and opacity', () => {
    for (const m of css.matchAll(/@keyframes (bm-[\w-]+) \{([\s\S]*?)\n\}/g)) {
      const props = [...m[2].matchAll(/^\s+([\w-]+):/gm)].map((x) => x[1]);
      expect(props.length).toBeGreaterThan(0);
      for (const p of props) expect(p === 'transform' || p === 'opacity').toBe(true);
    }
  });
  it('draws its moving light only where a border can be cut out of a box', () => {
    expect(css).toMatch(/@supports \(mask-composite: exclude\) or \(-webkit-mask-composite: xor\) \{\s+\.bmg,\s+\.bme \{\s+display: block;/);
  });
});

describe('the "is writing" pill (71)', () => {
  it('says what the agent does when the engine says', () => {
    expect(WE.doing('Claude Code')).toBe('Claude Code is writing');
    expect(WE.doing('Codex', 'run')).toBe('Codex is running a command');
    expect(WE.doing('Codex', 'command')).toBe('Codex is running a command');
    expect(WE.doing('Muse', 'read')).toBe('Muse is reading');
  });
});

describe('Effects before the first paint (79)', () => {
  const run = (kept: string | null, reduce: boolean) => {
    const attrs: Record<string, string> = {};
    const g = {
      localStorage: { getItem: (k: string) => (k === 'lumen.effects' ? kept : null) },
      matchMedia: () => ({ matches: reduce }),
      document: { documentElement: { setAttribute: (k: string, v: string) => (attrs[k] = v) } },
    };
    new Function('localStorage', 'matchMedia', 'document', fs.readFileSync(path.join(__dirname, '../static/accent.js'), 'utf8'))(g.localStorage, g.matchMedia, g.document);
    return attrs['data-effects'];
  };
  it('is Calm unless chosen, the choice when kept, and Off under reduced motion', () => {
    expect(run(null, false)).toBe('calm');
    expect(run('full', false)).toBe('full');
    expect(run('off', false)).toBe('off');
    expect(run('nonsense', false)).toBe('calm');
    expect(run('full', true)).toBe('off');
  });
});
