// The dither background (round 16, lane background; docs/reports/R16-BACKGROUND.md): the person's own choice on this
// device, never part of a theme's colours and never sent to the engine. Kept in the browser's storage as one small
// record. This file is in the first script (start.ts reads it), so it holds only the names and the record.

/** None, three dot patterns, the shipped photo (CC0) and the person's own picture. */
export const SCENES = ['none', 'dunes', 'glow', 'tide', 'lake', 'own'] as const;
export type Scene = (typeof SCENES)[number];
/** Quiet: a thick veil and light ink; Clear: a thin veil and a stronger ink (the drawings' numbers, dots.css). */
export const STRENGTHS = ['quiet', 'clear'] as const;
export type Strength = (typeof STRENGTHS)[number];
/** The ink's colour: one of the theme's tokens (the name after --color-), so it follows every theme. */
export const INKS = ['acc', 'tx', 'amber', 'sw-plum', 'red'] as const;
export type Ink = (typeof INKS)[number];

/** Round 17: how a picture (Lake or Your picture) is drawn: in one of the scenes' ways of drawing dots (Lake's plain
 *  dots, Dunes' bands, Glow's light from a corner, Tide's waves), or Translucent: the picture as it is, softly, under
 *  see-through panes. */
export const STYLES = ['lake', 'dunes', 'glow', 'tide', 'translucent'] as const;
export type Style = (typeof STYLES)[number];
export const isPicture = (s: Scene) => s === 'lake' || s === 'own';

export interface DotsPrefs {
  scene: Scene;
  strength: Strength;
  ink: Ink;
  style: Style;
}
export const DOTS_KEY = 'lumen.dots';
export const DOTS_DEFAULT: DotsPrefs = { scene: 'none', strength: 'quiet', ink: 'acc', style: 'lake' };

const one = <T extends string>(list: readonly T[], v: unknown, d: T): T => (list.includes(v as T) ? (v as T) : d);

/** What this device keeps (None when nothing, or something unreadable, is kept). */
export function readDots(): DotsPrefs {
  try {
    const o = JSON.parse(localStorage.getItem(DOTS_KEY) || '{}') as Partial<DotsPrefs>;
    const scene = one(SCENES, o.scene, 'none');
    return { scene, strength: one(STRENGTHS, o.strength, 'quiet'), ink: one(INKS, o.ink, 'acc'), style: one(STYLES, o.style, 'lake') };
  } catch {
    return { ...DOTS_DEFAULT };
  }
}

export function writeDots(p: DotsPrefs) {
  try {
    if (p.scene === 'none' && p.strength === 'quiet' && p.ink === 'acc' && p.style === 'lake') localStorage.removeItem(DOTS_KEY);
    else localStorage.setItem(DOTS_KEY, JSON.stringify(p));
    localStorage.removeItem('lumen.motion.landscape');
  } catch {
    /* storage refused: the choice holds until the app closes */
  }
}
