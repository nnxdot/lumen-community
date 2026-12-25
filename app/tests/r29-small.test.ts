// Round 29, lane small: the no-project tile's tokens (124) and the themes made before them.
import { describe, expect, it } from 'vitest';
import { compile, oldNoproj } from '../src/lib/theme/compile';
import LUMEN from '../src/lib/theme/builtin/lumen.json';
import PHOSPHOR from '../src/lib/theme/builtin/phosphor.json';
import { checkTheme } from '../src/lib/theme/format';
import type { Theme } from '../src/lib/protocol/types-themes';

describe('124: the no-project tile', () => {
  it('both built-in themes give a pale tile and a muted mark, in light and dark', () => {
    for (const t of [LUMEN, PHOSPHOR])
      for (const m of ['light', 'dark'] as const) {
        const mode = (t as unknown as Theme).modes[m] as Record<string, string>;
        expect(mode.noproj, `${t.id} ${m}`).toBeTruthy();
        expect(mode['noproj-mark'], `${t.id} ${m}`).toBeTruthy();
      }
  });
  it('a theme made before (noproj set, no noproj-mark) keeps its white mark; one that sets both, or neither, gets none of that', () => {
    expect(oldNoproj({ noproj: '#6f6f69' })).toEqual(['--color-noproj-mark: var(--face-ink);']);
    expect(oldNoproj({ noproj: '#ebe7e0', 'noproj-mark': '#857f75' })).toEqual([]);
    expect(oldNoproj({ acc: '#2459b8' })).toEqual([]);
    expect(oldNoproj(undefined)).toEqual([]);
    const old = { format: 'lumen-theme/1', id: 'my-next', name: 'My Next', by: 'person', modes: { light: { noproj: '#6f6f69' }, dark: { noproj: '#656361' } }, fonts: { body: 'Figtree', mono: 'JetBrains Mono', title: 'Figtree', titleCase: 'none' }, shape: { radius: 1 }, density: 'normal', rules: 'none', icons: 'solar', material: 'none', motion: 'normal' } as unknown as Theme;
    expect(checkTheme(old)).toEqual([]);
    const css = compile({ theme: old, version: 1 } as never).css;
    expect(css).toContain('--color-noproj: #6f6f69; --color-noproj-mark: var(--face-ink);');
    expect(css).toContain('--color-noproj: #656361; --color-noproj-mark: var(--face-ink);');
    const now = { ...old, id: 'new-next', modes: { light: { noproj: '#ebe7e0', 'noproj-mark': '#857f75' } } } as unknown as Theme;
    expect(compile({ theme: now, version: 1 } as never).css).not.toContain('face-ink');
  });
  it('the token is one a theme may set (the format knows it)', () => {
    const t = { format: 'lumen-theme/1', id: 'quiet', name: 'Quiet', by: 'agent', modes: { light: { 'noproj-mark': 'var(--color-m2)' } }, fonts: { body: 'Figtree', mono: 'JetBrains Mono', title: 'Figtree', titleCase: 'none' }, shape: { radius: 1 }, density: 'normal', rules: 'none', icons: 'solar', material: 'none', motion: 'normal' } as unknown as Theme;
    expect(checkTheme(t)).toEqual([]);
  });
});
