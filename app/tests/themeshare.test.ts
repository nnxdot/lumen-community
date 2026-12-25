// Round 18 (lane themeshare): the sharing fields' rules and credits, the same cases as lumen-proto themeshare.rs.
import { describe, expect, it } from 'vitest';
import { BASE, ICON_SETS, checkTheme, fontAllowed } from '../src/lib/theme/format';
import { FONT_KINDS, GOOGLE_FONTS, PACKAGED_SETS, SHIPPED, fileProblems, fillCredits, shareProblems, shareText, type SharedTheme } from '../src/lib/themeshare/share';

const next = (): SharedTheme => structuredClone(BASE) as SharedTheme;

describe('themeshare', () => {
  it('offers a real list of fonts by kind, and six whole icon sets', () => {
    expect(GOOGLE_FONTS.length).toBeGreaterThanOrEqual(60);
    for (const k of FONT_KINDS) expect(GOOGLE_FONTS.filter((f) => f.kind === k).length).toBeGreaterThanOrEqual(6);
    for (const f of GOOGLE_FONTS) {
      expect(fontAllowed(f.family), f.family).toBe(true);
      expect(SHIPPED.some((s) => s.family === f.family)).toBe(false);
    }
    expect(PACKAGED_SETS.length).toBeGreaterThanOrEqual(6);
    for (const s of PACKAGED_SETS) expect((ICON_SETS as readonly string[]).includes(s.set), s.set).toBe(true);
  });

  it('holds the sharing fields to the same rules as the engine', () => {
    expect(shareProblems({ author: 'Sam', description: 'Warm paper.', version: '1.0', licence: 'CC-BY-4.0' })).toEqual([]);
    const p = shareProblems({ author: 'x'.repeat(61), version: '1.0 beta', licence: '<script>', credits: [{ for: 'nope' as 'font', name: '', author: '', licence: '', link: 'http://x.example' }] });
    expect(p.length).toBe(6);
    const t = next();
    t.author = 'a\u0007b';
    expect(checkTheme(t).some((x) => x.startsWith('author'))).toBe(true);
  });

  it('fills credits for what the theme uses and keeps its own picture credits', () => {
    const t = next();
    t.fonts = { ...t.fonts, body: 'Nunito', mono: 'JetBrains Mono', title: 'Some Unknown Family' };
    t.icons = 'set';
    t.iconSet = { set: 'lucide' };
    t.credits = [
      { for: 'font', name: 'Some Unknown Family', author: 'A Person', licence: 'OFL-1.1', link: '' },
      { for: 'font', name: 'Lora', author: 'stale', licence: '', link: '' },
      { for: 'picture', name: 'Dunes at dusk', author: 'Me', licence: 'CC0-1.0', link: '' },
    ];
    const c = fillCredits(t);
    expect(c.map((x) => x.name)).toEqual(['Nunito', 'JetBrains Mono', 'Some Unknown Family', 'Lucide', 'Dunes at dusk']);
    expect(c[0].link).toBe('https://fonts.google.com/specimen/Nunito');
    expect(c[2].author).toBe('A Person');
    expect(shareProblems({ credits: c })).toEqual([]);
  });

  it('exports a file that imports clean, and lists every problem of a bad one', async () => {
    const t = next();
    t.id = 'paper';
    t.name = 'Paper';
    t.by = 'person';
    t.author = 'Sam';
    const text = shareText(t);
    expect(JSON.parse(text).credits.length).toBeGreaterThan(0);
    expect(await fileProblems(text)).toEqual([]);
    expect(await fileProblems('nope')).toEqual(['The file is not JSON.']);
    const bad = JSON.parse(text);
    bad.fonts.body = '<b>';
    bad.version = 'one two';
    bad.icons = 'set';
    bad.iconSet = { set: 'not-a-set' };
    const p = await fileProblems(JSON.stringify(bad));
    expect(p.length).toBeGreaterThanOrEqual(3);
    expect(p.join(' ')).toMatch(/fonts\.body/);
    expect(p.join(' ')).toMatch(/version/);
    expect(p.join(' ')).toMatch(/not-a-set/);
  });
});
