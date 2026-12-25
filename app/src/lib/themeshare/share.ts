// Round 18 (lane themeshare): a theme's sharing fields, the same rules as the engine's (lumen-proto themeshare.rs):
// author (a display name the person types), description, version, licence and credits [{for, name, author, licence,
// link}], filled for the fonts and icon sets Lumen knows (known.json, which the engine reads too).
import KNOWN from './known.json';
import type { Theme } from '../protocol/types-themes';

import { L, type CreditFor, type ThemeCredit, type ThemeShareFields } from './rules';
export { shareProblems, type CreditFor, type ThemeCredit, type ThemeShareFields } from './rules';
export type SharedTheme = Theme & ThemeShareFields;

export interface KnownFont { family: string; kind: string; author: string; licence: string; link?: string }
export interface KnownSet { set: string; name: string; author: string; licence: string; link: string; package?: string; version?: string; packaged?: boolean }
export const SHIPPED: readonly KnownFont[] = KNOWN.shipped;
export const GOOGLE_FONTS: readonly KnownFont[] = KNOWN.googleFonts;
export const ICON_SETS_KNOWN: readonly KnownSet[] = KNOWN.iconSets as KnownSet[];
export const PACKAGED_SETS: readonly KnownSet[] = ICON_SETS_KNOWN.filter((s) => s.packaged);
export const FONT_KINDS = ['sans', 'serif', 'mono', 'display', 'pixel', 'handwriting'] as const;
export const EXT = '.lumen-theme';

export const googleLink = (family: string) => `https://fonts.google.com/specimen/${family.replace(/ /g, '+')}`;
const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

function fontCredit(family: string): ThemeCredit {
  const f = [...SHIPPED, ...GOOGLE_FONTS].find((x) => same(x.family, family));
  if (f) return { for: 'font', name: f.family, author: f.author, licence: f.licence, link: f.link || googleLink(f.family) };
  return { for: 'font', name: family, author: '', licence: '', link: googleLink(family) };
}

/** The credits a theme carries (themeshare.rs fill_credits): its fonts and icon set, then its own picture credits. */
export function fillCredits(t: SharedTheme): ThemeCredit[] {
  const mine = Array.isArray(t.credits) ? t.credits : [];
  const own = (f: CreditFor, n: string) => mine.find((c) => c.for === f && same(c.name, n));
  const out: ThemeCredit[] = [];
  for (const fam of [t.fonts.body, t.fonts.mono, t.fonts.title]) {
    if (out.some((c) => same(c.name, fam))) continue;
    const k = fontCredit(fam);
    out.push(k.author ? k : (own('font', fam) ?? k));
  }
  const set = t.icons === 'solar' ? 'solar' : t.icons === 'pixel' ? 'pixel' : t.icons === 'set' ? t.iconSet?.set : undefined;
  const s = set ? ICON_SETS_KNOWN.find((x) => x.set === set) : undefined;
  if (s) {
    if (s.licence) out.push({ for: 'icons', name: s.name, author: s.author, licence: s.licence, link: s.link });
  } else if (set) {
    out.push(own('icons', set) ?? { for: 'icons', name: set, author: '', licence: '', link: `https://icon-sets.iconify.design/${set}/` });
  }
  // Round 18 (lane marks): its agent marks (marks.rs marks_credit): the person's own credit, else by its author, Lumen
  // for Lumen's, Agent for an agent's.
  const tm = t as SharedTheme & { marks?: unknown };
  if (tm.marks) out.push(mine.find((c) => c.for === 'marks') ?? { for: 'marks', name: `${t.name.trim()} agent marks`, author: t.author?.trim() || (t.by === 'lumen' ? 'Lumen' : t.by === 'agent' ? 'Agent' : ''), licence: t.licence ?? '', link: '' });
  out.push(...mine.filter((c) => c.for === 'picture'));
  return out.slice(0, L.credits);
}

/** A theme as a shared file: its credits filled, `by` kept, nothing of this device's. */
export function shareText(t: SharedTheme): string {
  const out: SharedTheme = { ...structuredClone(t), credits: fillCredits(t) };
  return JSON.stringify(out, null, 2) + '\n';
}

/** Each problem a file read in has, in a list (the same rules as an agent's theme: format.ts checkTheme, which runs
 * shareProblems too); empty when it may be imported. */
export async function fileProblems(text: string): Promise<string[]> {
  let t: SharedTheme;
  try {
    t = JSON.parse(text);
  } catch {
    return ['The file is not JSON.'];
  }
  if (!t || typeof t !== 'object' || typeof t.id !== 'string') return ['The file is not a Lumen theme (no id).'];
  const { BASE, checkTheme } = await import('../theme/format');
  const full = { ...structuredClone(BASE), ...t, modes: { light: { ...(t.modes?.light ?? {}) }, dark: { ...(t.modes?.dark ?? {}) } }, fonts: { ...BASE.fonts, ...(t.fonts ?? {}) }, shape: { ...BASE.shape, ...(t.shape ?? {}) } } as Theme;
  return checkTheme(full);
}
