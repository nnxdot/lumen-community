// Round 25, lane fix (Sam: "let users pick 1 or the other (icon working glow or the line one)"): how a working thread
// shows in the lists. The glow by default; the choice kept on this device and on the root before the first paint;
// the rows draw one or the other, never both; Phosphor's oil strip only for the line.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

const src = (f: string) => fs.readFileSync(path.join(__dirname, '../src/lib', f), 'utf8');
const store = new Map<string, string>();
const attrs = new Map<string, string>();
beforeEach(() => {
  store.clear();
  attrs.clear();
  vi.resetModules();
  vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) });
  vi.stubGlobal('document', { documentElement: { setAttribute: (k: string, v: string) => void attrs.set(k, v) } });
});

describe('the working row mark (round 25)', () => {
  it('is the glow on its icon until chosen, and on the root at once', async () => {
    const m = await import('../src/lib/work-mark.svelte');
    expect(m.workMark.chosen).toBe('glow');
    expect(m.workMark.line).toBe(false);
    expect(attrs.get('data-work-mark')).toBe('glow');
  });
  it('keeps the line on this device, and forgets it when the glow is chosen again', async () => {
    const m = await import('../src/lib/work-mark.svelte');
    m.setWorkMark('line');
    expect(store.get('lumen.workMark')).toBe('line');
    expect(attrs.get('data-work-mark')).toBe('line');
    expect(m.workMark.line).toBe(true);
    m.setWorkMark('glow');
    expect(store.has('lumen.workMark')).toBe(false);
    expect(attrs.get('data-work-mark')).toBe('glow');
  });
  it('reads a kept line back, and anything else as the glow', async () => {
    store.set('lumen.workMark', 'line');
    expect((await import('../src/lib/work-mark.svelte')).workMark.chosen).toBe('line');
    vi.resetModules();
    store.set('lumen.workMark', 'both');
    expect((await import('../src/lib/work-mark.svelte')).workMark.chosen).toBe('glow');
  });
  it('is on the root before the first paint (static/accent.js)', () => {
    const js = fs.readFileSync(path.join(__dirname, '../static/accent.js'), 'utf8');
    expect(js).toMatch(/localStorage\.getItem\('lumen\.workMark'\) === 'line' \? 'line' : 'glow'/);
  });
  it('rows draw the line or the glow, never both, on a computer and a phone', () => {
    for (const f of ['screens/InboxRow.svelte', 'phone/PRow.svelte']) {
      const s = src(f);
      expect(s).toMatch(/\{#if live && workMark\.line\}<Beam size="line" active colour=\{cc\} \/>\{\/if\}/);
      // every comet of a working row stands down where the line is drawn
      const comets = s.match(/<Comet [^>]*\/>/g) ?? [];
      expect(comets.length).toBe(3);
      expect(s.match(/!\(live && workMark\.line\)\}<Comet \{live\}/g)?.length).toBe(2);
      expect(s).toMatch(/face\.ring && !\(live && workMark\.line\)/);
      expect(s).toMatch(/sw && !workMark\.line/);
    }
  });
  it("Phosphor's oil strip is the line, drawn only where the line is chosen", () => {
    // Round 26 (lane look, item 42): the strip is drawn in the line itself (Phosphor's use of the line's hooks), 4 px and
    // square from Phosphor's own work.line; the rows draw the line only where it is chosen.
    const css = src('phosphor/phosphor.css');
    expect(css).toMatch(/:root\[data-look-material='oil'\] \.bmr\.bm-line \.bml \{[^}]*var\(--phos-oil-strip/);
    expect(css).not.toMatch(/:has\(\.stl > \.shim\)::after/);
    for (const f of ['screens/InboxRow.svelte', 'phone/PRow.svelte']) expect(src(f), f).toMatch(/\{#if live && workMark\.line\}<Beam size="line"/);
    expect(JSON.parse(src('theme/builtin/phosphor.json')).work).toEqual({ line: { thickness: 4, shape: 'square' } });
  });
  it('the line shows under any effects, and moves wherever something may move', () => {
    const s = src('ui/Beam.svelte');
    expect(s).toMatch(/const shown = \$derived\(active\);/);
    expect(s).toMatch(/effects\.now === 'full' \|\| size === 'line' \|\| budget\.lead === me/);
  });
});
