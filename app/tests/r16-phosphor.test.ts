// Round 16, lane phosphor: the Phosphor theme's file and its pixel icons (docs/reports/R16-PHOSPHOR.md).
import { describe, expect, it } from 'vitest';
import { ICONS } from '../src/lib/ui/icons';
import '../src/lib/ui/icons-more';
import '../src/lib/ui/icons-proj';
import '../src/lib/tools/icons-tools';
import '../src/lib/screens/settings/icons-health';
import '../src/lib/screens/settings/icons-setup';
import '../src/lib/screens/settings/icons-r9';
import '../src/lib/screens/settings/icons-r5';
import '../src/lib/cloud/icons-cloud';
import '../src/lib/voice/icons-voice';
import '../src/lib/markdown/icons-visual';
import { MICONS } from '../src/lib/media/icons-media';
import { GLYPH, PATHS } from '../src/lib/phosphor/pixel-icons';
import { pixelBox } from '../src/lib/phosphor/look.svelte';
import theme from '../src/lib/theme/builtin/phosphor.json';
import { build, cr } from '../tools/phosphor.mjs';

describe('the Phosphor theme (lane phosphor)', () => {
  it('every icon the app can draw has a 9x9 glyph', () => {
    const names = [...Object.keys(ICONS), ...Object.keys(MICONS).map((n) => 'media:' + n)];
    const missing = names.filter((n) => !GLYPH[n] || !PATHS[GLYPH[n]]);
    expect(missing).toEqual([]);
    for (const d of Object.values(PATHS)) for (const m of d.matchAll(/M(\d+) (\d+)h(\d+)/g)) expect(+m[1] + +m[3] <= 9 && +m[2] <= 8).toBe(true);
  });
  it('a glyph is drawn in whole squares, as old Lumen snapped it (9, 18, 27 px)', () => {
    expect(pixelBox(16).cell).toBe(2);
    expect(pixelBox(12).cell).toBe(1);
    expect(pixelBox(14).cell).toBe(2);
    expect(pixelBox(27).cell).toBe(3);
    expect(pixelBox(9)).toEqual({ cell: 1, view: '0 0 9 9' });
  });
  it("the theme file is what tools/phosphor.mjs makes, with old Lumen's colours and every text pair at 4.5:1", () => {
    const { modes, bad } = build();
    expect(bad).toEqual([]);
    expect(theme.modes).toEqual(modes);
    expect(theme.modes.dark.g).toBe('#0B0B09');
    expect(theme.modes.dark.tx).toBe('#ECE5D3');
    expect(theme.modes.dark.acc).toBe('#FFB000');
    expect(theme.modes.light.g).toBe('#F2EDE0');
    expect(theme.modes.light.tx).toBe('#1A1814');
    expect(theme.modes.light.acc).toBe('#B46A00');
    for (const m of ['light', 'dark'] as const) {
      const t = theme.modes[m] as Record<string, string>;
      for (const [a, b] of [['tx', 'g'], ['m1', 'g'], ['m2', 'g'], ['m2', 's2'], ['acc-on', 'acc'], ['acc-tx', 'g'], ['red', 'g'], ['green', 'g'], ['amber', 'g'], ['blue', 'g']]) expect(cr(t[a], t[b]), `${m} ${a} on ${b}`).toBeGreaterThanOrEqual(4.5);
    }
    expect(theme).toMatchObject({ format: 'lumen-theme/1', id: 'phosphor', fonts: { title: 'Silkscreen', titleCase: 'upper' }, shape: { radius: 0 }, rules: 'hairline', icons: 'pixel', material: 'oil', motion: 'dissolve' });
  });
});
