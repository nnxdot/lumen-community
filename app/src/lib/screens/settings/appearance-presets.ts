import type { Theme } from '../../protocol/types-themes';
import type { Accent } from '../../accent';
import { ACCENT_TOKENS } from '../../theme/accents';
import type { Size } from './prefs-r9';

export const presets = [
  { name: 'Compact', density: 'compact', radius: 0.4, size: 's', sample: 12, pad: 6 },
  { name: 'Classic', density: 'normal', radius: 0.75, size: 'm', sample: 14, pad: 10 },
  { name: 'Soft', density: 'roomy', radius: 1, size: 'l', sample: 15, pad: 13 },
] as const;
export type Preset = typeof presets[number];

export function selectedPreset(theme: Theme, size: Size) {
  return presets.find(p => p.density === theme.density && p.radius === theme.shape.radius && size === p.size);
}

// Next's accent lives on the device. Other themes already carry their own palette.
// Never repurpose a person's existing "My …" copy to store a preset.
export function presetTheme(source: Theme, preset: Preset, id: string, accent: Accent): Theme {
  const theme = structuredClone(source);
  if (source.id === 'lumen') {
    for (const mode of ['light', 'dark'] as const) Object.assign(theme.modes[mode], ACCENT_TOKENS[accent][mode]);
  }
  const base = source.name.replace(/ · (Compact|Classic|Soft)$/, '');
  theme.id = id;
  theme.name = Array.from(base).slice(0, 47).join('') + ' · ' + preset.name;
  theme.by = 'person';
  theme.density = preset.density;
  theme.shape.radius = preset.radius;
  return theme;
}
