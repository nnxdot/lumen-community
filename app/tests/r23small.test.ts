// Round 23, lane small (docs/reports/R23-SMALL.md). Settings → Tools without "What each agent gets"; a project icon's
// `inFolder`; Lumen's own look (lumen.json, written from the stylesheets by tools/theme-lumen.mjs; build 12's since lane fix);
// and no colour literal in the screen files this lane changed (BUILD-COMMON "Themes cover every new screen").
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { literals } from './reach-theme.test';
import { WTL } from '../src/lib/tools/words-tools';
import { NEXT } from '../src/lib/theme/look';
import { checkTheme } from '../src/lib/theme/format';
import { check, ProjectIcon } from '../src/lib/protocol/schema';
import lumen from '../src/lib/theme/builtin/lumen.json';

const LIB = join(__dirname, '..', 'src', 'lib');
const read = (f: string) => readFileSync(join(LIB, f), 'utf8');

// Round 23 settings (lane fix; Sam, 2026-12-05: "So next will look like next with just the small things changed"):
// Next's own look was build 12's again: Paper's warm paper grounds, hairlines and 0.4 corners were Paper's own taste, not
// fixes, and are not Next's (docs/reports/R23S-FIX.md lists each). Round 26 (lane look, item 35; Sam: "Colors for base
// Next look is good", r26-notes/7-colours.html): the grounds, greys and text are the approved base look's
// (docs/reports/R26-LOOK.md); still no hairlines and full corners.
const ACC_PALE = 'var(--color-acc-pale)';
const NEXT26 = {
  light: { g: '#fbfaf7', 'ground-detail': '#fbfaf7', 'ground-list': '#eeebe4', 'ground-side': '#e7e4dd', side: '#eeebe4', head: '#f2f0ea', s1: '#eae6df', s2: '#e6e2da', hov: '#e8e5de', sel: ACC_PALE, 'side-hov': '#e3e0d9', 'side-sel': '#d5dbd3', chosen: '#ffffff', pop: '#ffffff', raise: '#ffffff', rule: '#e4dfd6', line: '#d6d0c5', tx: '#1a1917', m1: '#4b4741', m2: '#67625a' },
  dark: { g: '#1e1d1b', 'ground-detail': '#1e1d1b', 'ground-list': '#141312', 'ground-side': '#12100f', side: '#141312', head: '#242120', s1: '#292826', s2: '#32302d', hov: '#2c2a29', sel: ACC_PALE, 'side-hov': '#181715', 'side-sel': ACC_PALE, chosen: '#484645', pop: '#292724', raise: '#292724', rule: '#2d2b28', line: '#3d3b37', tx: '#f0ece6', m1: '#c2beb8', m2: '#a39f99' },
} as const;
/** #fff as #ffffff, so a short hex the theme tool writes reads as its long one. */
const long = (v: string | undefined) => (v && /^#[0-9a-f]{3}$/i.test(v) ? '#' + [...v.slice(1)].map((c) => c + c).join('') : v)?.toLowerCase();

describe('r23-small', () => {
  it('Settings → Tools has no "What each agent gets" and no line leading into it', () => {
    expect(existsSync(join(LIB, 'tools/AgentReach.svelte'))).toBe(false);
    expect(existsSync(join(LIB, 'tools/words-reach.ts'))).toBe(false);
    expect(existsSync(join(LIB, 'tools/reach.css'))).toBe(false);
    expect(read('tools/ToolsPart.svelte')).not.toMatch(/AgentReach|WTL\.given/);
    expect(JSON.stringify(WTL)).not.toMatch(/what each one gets/i);
  });

  it("a project's icon may say inFolder, and an older engine's (without it) still reads", () => {
    expect(check(ProjectIcon, { v: 'abc123abc123', from: 'picked', name: 'brand/mark.svg', inFolder: true }, true)).toEqual([]);
    expect(check(ProjectIcon, { v: 'abc123abc123', from: 'found', name: 'favicon.svg' }, true)).toEqual([]);
  });

  it("Lumen's own look is round 26's approved one: its grounds, greys and text in light and dark, no hairlines, full corners", () => {
    for (const mode of ['light', 'dark'] as const) {
      const m = (lumen.modes as Record<string, Record<string, string>>)[mode];
      for (const [k, v] of Object.entries(NEXT26[mode])) expect(long(m[k]), `${mode} ${k}`).toBe(v);
    }
    expect(lumen.rules).toBe('none');
    expect(lumen.shape.radius).toBe(1);
    expect(NEXT.attrs.rules).toBe('none');
    expect(read('../app.css')).not.toMatch(/--radius-scale: 0\.4;/);
    expect(lumen.modes.light.acc).toBe('#0c6f61');
  });

  it("Lumen's own look passes every theme check, every contrast pair in light and dark", () => {
    expect(checkTheme(lumen as never)).toEqual([]);
  });

  it('the hairlines are only for a theme that asks for them by name, never Next\'s own', () => {
    const css = read('phosphor/phosphor.css');
    expect(css).not.toMatch(/:root:not\(\[data-look-rules='none'\]\)/);
    expect(css).toMatch(/:root\[data-look-rules='hairline'\] \{/);
    expect(css).toMatch(/:root\[data-look-rules='hairline'\] \*,/);
  });

  it('no colour literal in the screen files this lane changed', () => {
    for (const f of ['tools/ToolsPart.svelte', 'tools/words-tools.ts']) expect(literals(read(f)), f).toEqual([]);
  });
});
