// THEMES.md: a theme file made into the look the page shows (look.ts): its colours for each mode as --color-* tokens,
// written only where the theme sets them (a token it leaves out keeps today's value, and one that follows another,
// as Send follows the accent, keeps following it); its fonts as stacks of the fonts the app ships; its corners as
// --radius-scale; and its css layer, already checked, scoped to it.
import type { Theme, ThemeKept } from '../protocol/types-themes';
import type { Compiled } from './look';
import { workLook } from './work';
import { EFFORT_FOLLOWS, fillMotionOf } from './effort';

const STACKS: Record<string, string> = {
  Figtree: "'Figtree', system-ui, sans-serif",
  'JetBrains Mono': "'JetBrains Mono', ui-monospace, monospace",
  Silkscreen: "'Silkscreen', 'JetBrains Mono', ui-monospace, monospace",
};
/** The fonts the app ships (their files are in the app). */
export const SHIPPED = Object.keys(STACKS);
/** Round 17: a Google Fonts family (checked: letters, digits and spaces) the engine keeps (webfonts.ts) goes first, the
 *  shipped Figtree after it while its faces arrive. */
export const fontStack = (f: string) => STACKS[f] ?? (/^[A-Za-z][A-Za-z0-9 ]{0,39}$/.test(f) ? `'${f}', ${STACKS.Figtree}` : STACKS.Figtree);

/** A value safe inside a declaration (checked already; this is the second guard). */
const safe = (v: string) => v.replace(/[;{}<>\\]/g, '');

/** The css layer's selectors scoped to this theme: `:root…` keeps its mode, anything else is under the root. */
function scoped(css: string, id: string): string {
  const root = `:root:root[data-look="${id}"]`;
  const noComments = css.replace(/\/\*[\s\S]*?\*\//g, '');
  return noComments.replace(/([^{}]+)\{([^{}]*)\}/g, (_, sel: string, body: string) => {
    const sels = sel
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean)
      .map((s) => (s.startsWith(':root') ? root + s.slice(5) : `${root} ${s}`));
    return `${sels.join(', ')} {${body}}\n`;
  });
}

// Round 29 (Sam's 124): the no-project tile is pale with a muted mark (`noproj-mark`). A theme made before that sets
// `noproj` (a dark tile, for a white mark) and no `noproj-mark` keeps its white mark, so it looks as it was saved.
export const oldNoproj = (mode: Record<string, string> | undefined): string[] =>
  mode && 'noproj' in mode && !('noproj-mark' in mode) ? ['--color-noproj-mark: var(--face-ink);'] : [];

export function compile(k: ThemeKept): Compiled {
  const t: Theme = k.theme;
  const id = t.id;
  const sel = (m: 'light' | 'dark') => `:root:root:root[data-look="${id}"][data-mode="${m}"]`;
  const tokens = (m: 'light' | 'dark') =>
    Object.entries(t.modes[m] ?? {})
      // Round 28: an effort token left as Next gives it (the accent) is left to the accent's ramp (theme/effort.ts).
      .filter(([n, v]) => EFFORT_FOLLOWS[n] !== v.trim())
      .map(([n, v]) => `--color-${n.replace(/[^a-z0-9-]/g, '')}: ${safe(v)};`)
      .concat(oldNoproj(t.modes[m]))
      .join(' ');
  const radius = Math.max(0, Math.min(1, Number(t.shape?.radius ?? 1)));
  const work = workLook(t.work);
  const props = `--radius-scale: ${radius}; --font-body: ${fontStack(t.fonts.body)}; --font-mono: ${fontStack(t.fonts.mono)}; --font-title: ${fontStack(t.fonts.title)}; ${work.props}`;
  const isNext = id === 'lumen';
  const css = isNext
    ? ''
    : [`:root:root[data-look="${id}"] { ${props} }`, `${sel('light')} { ${tokens('light')} }`, `${sel('dark')} { ${tokens('dark')} }`, t.css ? scoped(t.css, id) : ''].filter(Boolean).join('\n');
  const attrs: Record<string, string> = {
    look: id,
    icons: t.icons,
    material: t.material,
    motion: t.motion,
    rules: t.rules,
    'title-case': t.fonts.titleCase,
    density: t.density,
    'fill-motion': fillMotionOf(t),
  };
  Object.assign(attrs, work.attrs);
  if (radius === 0) attrs.square = '';
  return { id, version: k.version, attrs, css };
}
