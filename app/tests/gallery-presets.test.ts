import { describe, expect, it } from 'vitest';
import { BASE, checkTheme } from '../src/lib/theme/format';
import { ACCENT_TOKENS } from '../src/lib/theme/accents';
import { presets, presetTheme, selectedPreset } from '../src/lib/screens/settings/appearance-presets';

describe('Appearance presets', () => {
  for (const p of presets) {
    it(p.name + ' keeps the device accent in both modes and matches only the coordinated settings', () => {
      const theme = presetTheme(BASE, p, 'preset-test', 'plum');
      expect(checkTheme(theme)).toEqual([]);
      expect(theme.modes.light).toMatchObject(ACCENT_TOKENS.plum.light);
      expect(theme.modes.dark).toMatchObject(ACCENT_TOKENS.plum.dark);
      expect(selectedPreset(theme, p.size)).toBe(p);
      expect(selectedPreset(theme, 'xl')).toBeUndefined();
      expect(selectedPreset({ ...theme, shape: { radius: 0 } }, p.size)).toBeUndefined();
    });
  }

  it('leaves custom theme data intact and avoids stacking preset names', () => {
    const source = structuredClone(BASE);
    source.id = 'custom';
    source.name = 'My look';
    source.fonts.title = 'Silkscreen';
    source.motion = 'dissolve';
    source.css = ':root .card { font-weight: 500; }';
    const before = structuredClone(source);
    const compact = presetTheme(source, presets[0], 'compact', 'orange');
    const soft = presetTheme(compact, presets[2], 'soft', 'blue');
    expect(source).toEqual(before);
    expect(soft).toEqual({ ...source, id: 'soft', by: 'person', name: 'My look · Soft', density: 'roomy', shape: { radius: 1 } });
    expect(soft.modes).not.toBe(source.modes);
    expect(compact.shape.radius).toBe(presets[0].radius);
  });
});
