// THEMES.md (round 16, lane theme): a theme file (`lumen-theme/1`) and the methods that keep themes in the engine.
// The engine's types are crates/lumen-proto/src/theme.rs; these must match them exactly.
import type { Id, Time } from './types';

type Empty = Record<string, never>;

export type ThemeBy = 'lumen' | 'agent' | 'person';
export type ThemeDensity = 'compact' | 'normal' | 'roomy';
export type ThemeRules = 'none' | 'hairline';
export type ThemeIcons = 'solar' | 'pixel' | 'set';
/** Round 17: an approved Iconify set and a map from Lumen's icon names to its own (icons "set"). */
export interface ThemeIconSet {
  set: string;
  map?: Record<string, string>;
}
export interface ThemeGlyph {
  body: string;
  width: number;
  height: number;
}
export type ThemeMaterial = 'none' | 'oil';
export type ThemeMotion = 'normal' | 'dissolve';
/** Round 28 (items 106, 107): the motion inside the effort capsule's fill. */
export type ThemeFillMotion = 'none' | 'sheen' | 'drift' | 'grain' | 'sparkle' | 'pixels';
export type ThemeTitleCase = 'none' | 'upper';
export type ThemeScene = 'none' | 'dunes' | 'glow' | 'tide';

export interface ThemeFonts {
  body: string;
  mono: string;
  title: string;
  titleCase: ThemeTitleCase;
}
export interface ThemeBackground {
  scene: ThemeScene;
  strength: 'quiet' | 'clear';
  /** A token name. */
  ink: string;
}
/** A theme file. Token names are today's --color-* without the prefix; a token left out keeps Next's value. */
export interface Theme {
  format: string;
  id: string;
  name: string;
  by: ThemeBy;
  modes: { light: Record<string, string>; dark: Record<string, string> };
  fonts: ThemeFonts;
  shape: { radius: number };
  density: ThemeDensity;
  rules: ThemeRules;
  icons: ThemeIcons;
  material: ThemeMaterial;
  motion: ThemeMotion;
  /** Round 28: the motion inside the effort capsule's fill; left out, `pixels` with the `oil` material, else `sheen`. */
  fillMotion?: ThemeFillMotion;
  /** The background it suggests. A built-in file writes `null` for none; the engine leaves it out. */
  background?: ThemeBackground;
  css?: string;
  iconSet?: ThemeIconSet;
  /** Round 18 (themeshare.rs): who made it, what it is, its version and licence, and its credits. */
  author?: string;
  description?: string;
  version?: string;
  licence?: string;
  credits?: { for: 'font' | 'icons' | 'picture' | 'marks'; name: string; author: string; licence: string; link: string }[];
  /** Round 18 (lane marks, marks.rs): its own agent marks. */
  marks?: import('../marks/types').ThemeMarks;
  /** Round 26 (lane look, theme_work.rs): how it draws a working thread's glow and line. */
  work?: import('../theme/work').ThemeWork;
  /** Round 28 (lane folders, thread_folders.rs): a folder's icon and picture where it has none, a new folder's name. */
  folders?: import('./types-folders').ThemeFolders;
}
export interface ThemeKept {
  theme: Theme;
  version: number;
  savedAt: Time;
  savedBy: ThemeBy;
  note?: string;
  builtin?: boolean;
}
export interface ThemeVersion {
  version: number;
  savedAt: Time;
  savedBy: ThemeBy;
  note?: string;
}
export interface ThemeMethods {
  'theme.list': { params: Empty; reply: { themes: ThemeKept[]; defaultTheme: string } };
  'theme.get': { params: { id: string; version?: number }; reply: { theme: ThemeKept; history: ThemeVersion[] } };
  'theme.save': { params: { theme: Theme; note?: string }; reply: { theme: ThemeKept } };
  'theme.delete': { params: { id: Id }; reply: Empty };
  'theme.restore': { params: { id: string; version: number }; reply: { theme: ThemeKept } };
  'theme.use': { params: { id: string }; reply: { defaultTheme: string } };
  'theme.report': { params: { id: string; version: number; problems: string[] }; reply: Empty };
  /** Round 17: a Google Fonts family a theme names, fetched once by the engine and kept: its faces as woff2, base64url. */
  'theme.icons': { params: { iconSet: ThemeIconSet }; reply: { set: string; credit: string; icons: Record<string, ThemeGlyph> } };
  'theme.font': { params: { family: string; /** r18-agyuse: only the family's name in its regular face, for the font menu's row. */ preview?: boolean }; reply: { family: string; faces: { weight: string; style: string; unicodeRange?: string; data: string }[] } };
}
export interface ThemeEvents {
  theme: { theme: ThemeKept };
  'theme.gone': { id: Id };
}
