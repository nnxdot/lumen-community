// THEMES.md: the app's theme checks against the cases the engine's are held to too (fixtures/themes/cases.json,
// crates/lumen-proto/tests/theme_cases.rs), the built-in files, and what a theme puts on the page.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { BASE, checkTheme, parseColour, TOKENS } from '../src/lib/theme/format';
import type { Theme } from '../src/lib/protocol/types-themes';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const cases = JSON.parse(fs.readFileSync(path.resolve(HERE, '../../fixtures/themes/cases.json'), 'utf8')).cases as { name: string; patch: Record<string, unknown>; ok: boolean; has?: string }[];

function caseTheme(patch: Record<string, unknown>): Theme {
  const t = JSON.parse(JSON.stringify(BASE)) as Theme & Record<string, unknown>;
  Object.assign(t, { id: 'case', name: 'Case', by: 'person', modes: { light: {}, dark: {} } });
  for (const [k, x] of Object.entries(patch)) {
    if (k === 'modes') for (const m of ['light', 'dark'] as const) Object.assign(t.modes[m], (x as Record<string, Record<string, string>>)[m] ?? {});
    else if (k === 'fonts' || k === 'shape') Object.assign(t[k] as object, x);
    else t[k] = x;
  }
  return t;
}

describe('theme checks', () => {
  for (const c of cases) {
    it(c.name, () => {
      const p = checkTheme(caseTheme(c.patch));
      expect(p.length === 0, p.join(' | ')).toBe(c.ok);
      if (c.has) expect(p.some((x) => x.includes(c.has!)), p.join(' | ')).toBe(true);
    });
  }
  it('every built-in file passes', () => {
    const dir = path.resolve(HERE, '../src/lib/theme/builtin');
    const files = fs.readdirSync(dir).filter((f) => f.endsWith('.json'));
    expect(files).toContain('lumen.json');
    for (const f of files) {
      const t = JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8')) as Theme;
      expect(checkTheme({ ...t, background: t.background ?? undefined }), f).toEqual([]);
      expect(t.id, f).toBe(f.replace(/\.json$/, ''));
    }
    expect(TOKENS.size).toBeGreaterThan(100);
  });
  it('reads colours as the engine does', () => {
    expect(parseColour('#fff')).toEqual([255, 255, 255, 1]);
    expect(parseColour('rgb(1 2 3 / 50%)')?.[3]).toBe(0.5);
    expect(parseColour('red')).toBeNull();
    expect(Math.round(parseColour('color-mix(in srgb, #ffffff 50%, #000000)')![0])).toBe(128);
  });
});
