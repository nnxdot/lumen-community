// Round 28 (lane themes): new words. Settings → Appearance → Make it yours, the effort capsule's fill motion (items 106,
// 107; THEMES.md "fillMotion").
import type { ThemeFillMotion } from './protocol/types-themes';

export const WR28T = {
  fillMotion: 'Effort fill',
  fillMotions: { none: 'Still', sheen: 'Sheen', drift: 'Drift', grain: 'Grain', sparkle: 'Sparkle', pixels: 'Pixels' } as Record<ThemeFillMotion, string>,
};
