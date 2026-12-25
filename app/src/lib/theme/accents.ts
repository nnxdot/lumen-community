// THEMES.md, "Make it yours": the five accents as a theme's tokens, for the Accent row under a theme that is not Next
// (under Next the accent stays this device's own, as before). The values are app.css's and dark.css's, which
// tools/accents.mjs and tools/dark.mjs made and checked at 4.5:1.
import type { Accent } from '../accent';

type Six = Record<'acc' | 'acc-hov' | 'acc-on' | 'acc-ring' | 'acc-pale' | 'acc-tx', string>;
export const ACCENT_TOKENS: Record<Accent, { light: Six; dark: Six }> = {
  teal: {
    light: { acc: '#0c6f61', 'acc-hov': '#09584d', 'acc-on': '#ffffff', 'acc-ring': '#d5e4df', 'acc-pale': '#d9ebe5', 'acc-tx': '#0c6f61' },
    dark: { acc: '#1f8373', 'acc-hov': '#0a7969', 'acc-on': '#ffffff', 'acc-ring': '#1e3e37', 'acc-pale': '#19332d', 'acc-tx': '#63c4b1' },
  },
  blue: {
    light: { acc: '#2459b8', 'acc-hov': '#0e44a1', 'acc-on': '#ffffff', 'acc-ring': '#d9e0ed', 'acc-pale': '#e1e7ef', 'acc-tx': '#2459b8' },
    dark: { acc: '#3167c8', 'acc-hov': '#3c72d3', 'acc-on': '#ffffff', 'acc-ring': '#243552', 'acc-pale': '#222c3e', 'acc-tx': '#679efe' },
  },
  plum: {
    light: { acc: '#7a3e8e', 'acc-hov': '#652979', 'acc-on': '#ffffff', 'acc-ring': '#e6dce6', 'acc-pale': '#ece3ea', 'acc-tx': '#7a3e8e' },
    dark: { acc: '#8f53a4', 'acc-hov': '#9a5daf', 'acc-on': '#ffffff', 'acc-ring': '#422e47', 'acc-pale': '#352836', 'acc-tx': '#c687dd' },
  },
  orange: {
    light: { acc: '#b8501f', 'acc-hov': '#a03a00', 'acc-on': '#ffffff', 'acc-ring': '#f0dfd4', 'acc-pale': '#f3e6dd', 'acc-tx': '#a9420b' },
    dark: { acc: '#b24b18', 'acc-hov': '#be5626', 'acc-on': '#ffffff', 'acc-ring': '#4d2c1a', 'acc-pale': '#3c261a', 'acc-tx': '#ed8052' },
  },
  ink: {
    light: { acc: '#1d1d1c', 'acc-hov': '#000000', 'acc-on': '#ffffff', 'acc-ring': '#d7d7d4', 'acc-pale': '#e0dfdd', 'acc-tx': '#1d1d1c' },
    dark: { acc: '#d3d0ce', 'acc-hov': '#eae7e5', 'acc-on': '#1c1c1b', 'acc-ring': '#4d4c4a', 'acc-pale': '#373634', 'acc-tx': '#ebe7e3' },
  },
};

/** The accent a theme's light colours are, if one of the five. */
export function accentOf(light: Record<string, string>): Accent | null {
  const acc = light.acc?.toLowerCase();
  for (const [a, v] of Object.entries(ACCENT_TOKENS)) if (v.light.acc === acc) return a as Accent;
  return null;
}
