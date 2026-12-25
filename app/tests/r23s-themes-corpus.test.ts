// Round 23 settings, lane themecheck (docs/reports/R23S-THEMECHECK.md): every theme a person could have kept
// (fixtures/themes/kept-corpus.json, made by checks/r23s-themes-corpus.mjs) through today's checks, the ones a device runs
// again before it puts a kept theme on (looks.svelte.ts show). A later change that adds a pair or a token, or moves one
// of Next's values, and so refuses a theme that build 13 took, fails here: the person would be put back on Next's look.
// The engine is held to the same answers (crates/lumen-proto/tests/theme_kept_corpus.rs).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkTheme } from '../src/lib/theme/format';
import type { Theme } from '../src/lib/protocol/types-themes';

const HERE = path.dirname(fileURLToPath(import.meta.url));
interface Entry { key: string; group: string; source: string; builtin: boolean; theme: Theme; okBuild13?: boolean; okNow: boolean; problemsNow?: string[] }
const corpus = JSON.parse(fs.readFileSync(path.resolve(HERE, '../../fixtures/themes/kept-corpus.json'), 'utf8')).themes as Entry[];

describe('every kept theme, through the checks a device runs before it puts one on', () => {
  it('the corpus holds every kind of theme the lane named', () => {
    const groups = new Set(corpus.map((e) => e.group));
    for (const g of ['built-in', 'stress', 'cases', 'paper', 'agent', 'themeshare', 'mine', 'b12 tokens']) expect(groups, g).toContain(g);
    expect(corpus.length).toBeGreaterThanOrEqual(35);
  });
  for (const e of corpus) {
    it(`${e.key}: today's answer is the corpus's`, () => {
      const p = checkTheme(e.theme);
      expect(p.length === 0, p.join(' | ')).toBe(e.okNow);
    });
  }
  it('no theme build 13 took is refused today', () => {
    const lost = corpus.filter((e) => e.okBuild13 !== false && checkTheme(e.theme).length > 0).map((e) => `${e.key}: ${checkTheme(e.theme)[0]}`);
    expect(lost).toEqual([]);
  });
  it('a built-in file passes its own checks (a device never checks it again)', () => {
    for (const e of corpus.filter((x) => x.builtin)) expect(checkTheme(e.theme), e.key).toEqual([]);
  });
});
