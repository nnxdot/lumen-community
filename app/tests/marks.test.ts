// Round 18 (lane marks): a theme's agent marks are held to the engine's rules (lumen-proto marks.rs check_marks).
import { describe, expect, it } from 'vitest';
import PHOSPHOR from '../src/lib/marks/phosphor.json';
import { marksProblems, MARK_AGENTS } from '../src/lib/marks/rules';
import { pixelPath } from '../src/lib/marks/draw.svelte';
import type { ThemeMarks } from '../src/lib/marks/types';

const copy = () => JSON.parse(JSON.stringify(PHOSPHOR)) as ThemeMarks;

describe('agent marks', () => {
  it("Phosphor's mascots are a whole set and pass", () => {
    const m = copy();
    for (const k of MARK_AGENTS.need) expect(m.agents[k], k).toBeTruthy();
    expect(marksProblems({ marks: m })).toEqual([]);
  });
  it('a set that misses or mixes lists every problem, as the engine does', () => {
    const m = copy();
    delete m.agents.codex;
    delete m.agents.bot;
    m.agents.hal = m.agents.claude;
    m.agents.cursor = { d: 'M0 0h9v9z', ink: { light: '#000000', dark: '#ffffff' } };
    m.agents.muse.rows![0] = '#.';
    m.agents.pi.ink = { light: '#f4f4f4', dark: m.agents.pi.ink!.dark };
    delete m.agents.devin.ink;
    const p = marksProblems({ marks: m });
    expect(p).toHaveLength(6);
    expect(p[0]).toContain('misses 2 of the agents Lumen knows: codex, bot');
    expect(p.some((x) => x.includes('names agents Lumen does not know: hal'))).toBe(true);
    expect(p.some((x) => x.includes('marks.agents.cursor gives a path in a pixel set'))).toBe(true);
  });
  it('a path set has one grid and one stroke; the bot takes no ink', () => {
    const agents = Object.fromEntries(MARK_AGENTS.need.map((k) => [k, k === 'bot' ? { d: 'M4 4h16v16h-16z' } : { d: 'M4 4h16v16h-16z', ink: { light: '#1a1814', dark: '#ece5d3' } }]));
    expect(marksProblems({ marks: { kind: 'path', grid: 24, stroke: 2, agents } })).toEqual([]);
    const bad = { kind: 'path' as const, grid: 24, stroke: 9, agents: { ...agents, claude: { d: '<script>', ink: agents.claude.ink }, bot: { d: 'M0 0z', ink: agents.claude.ink } } };
    expect(marksProblems({ marks: bad })).toHaveLength(3);
  });
  it('a pixel mark is drawn as runs of squares', () => {
    expect(pixelPath(['##.', '..#'])).toBe('M0 0h2v1h-2zM2 1h1v1h-1z');
  });
});
