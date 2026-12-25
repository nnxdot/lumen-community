// THEMES.md: a theme file's checks, the same as the engine's (crates/lumen-proto/src/theme.rs `check`), checked
// against the same cases (fixtures/themes/cases.json, by tests/themes.test.ts and the engine's own test). The app
// uses them before it saves or imports a theme, and in the browser's MockEngine; the engine checks again on every
// save, and its word is the one that counts. Not in the first script: loaded with Settings → Appearance, an import,
// or a theme that is not Next.
import { shareProblems } from '../themeshare/rules';
import { marksProblems } from '../marks/rules';
import { workProblems } from './work';
import { themeFoldersProblems } from '../folders/rules';
import type { Theme } from '../protocol/types-themes';

export const THEME_FORMAT = 'lumen-theme/1';
import { normal, THEME_DEFAULT } from './look';
export { normal, THEME_DEFAULT };
export const SHIPPED_FONTS = ['Figtree', 'JetBrains Mono', 'Silkscreen'] as const;
/** Round 17: a Google Fonts family by its name (as the engine's web_font_name): the engine fetches it and keeps it. */
export const webFontName = (f: string) => typeof f === 'string' && /^[A-Za-z](?:[A-Za-z0-9]| (?! ))*$/.test(f) && f.length <= 40 && !f.endsWith(' ');
export const fontAllowed = (f: string) => (SHIPPED_FONTS as readonly string[]).includes(f) || webFontName(f);
export const CSS_HOOKS = ['lst', 'det', 'dh', 'comp', 'conv', 'msg', 'bub', 'md', 'ir', 'k', 'ib', 'pop', 'card', 'hd', 'srow', 'chip', 'sdlg', 'toast', 'avl', 'rqb', 'wkl', 'wkg', 'endc'] as const;
const CSS_STATES = ['on', 'sel'];
export const THEME_CONTRAST = 4.5;
/** Round 28 (items 106, 107): the motions a theme may give the effort capsule's fill (theme.rs ThemeFillMotion). */
export const FILL_MOTIONS = ['none', 'sheen', 'drift', 'grain', 'sparkle', 'pixels'] as const;
const ID_CHARS = 40;
const NAME_CHARS = 60;
const CSS_BYTES = 16_000;
const CSS_RULES = 200;

/** Next's own file: the base every theme's left-out tokens fall back to (base.ts, with `effective`: lane join of round
 *  16 moved both there, so Settings → Appearance's themes don't bring this whole checker into Settings' first load). */
export { BASE, effective } from './base';
import { BASE, effective } from './base';
/** Every token a theme may set. */
export const TOKENS: ReadonlySet<string> = new Set([...Object.keys(BASE.modes.light), ...Object.keys(BASE.modes.dark)]);

/** The pairs of text and ground that must read at 4.5:1 in both modes (theme.rs CONTRAST_PAIRS). */
export const CONTRAST_PAIRS: readonly [string, string][] = [
  ...['g', 'side', 'ground-side', 'ground-list', 'ground-detail', 's1', 's2', 'hov', 'sel', 'pop', 'raise', 'chosen', 'head', 'side-hov', 'side-sel', 'key-soft', 'acc-pale', 'dadd', 'ddel'].map((g) => ['tx', g] as [string, string]),
  ...['g', 'side', 'ground-side', 'ground-list', 'ground-detail', 's1', 's2', 'hov', 'sel', 'pop', 'raise', 'chosen', 'head', 'side-hov', 'side-sel'].map((g) => ['m1', g] as [string, string]),
  ...['g', 'side', 'ground-side', 'ground-list', 'ground-detail', 's1', 'hov', 'sel', 'pop', 'raise', 'head'].map((g) => ['m2', g] as [string, string]),
  ['acc-on', 'acc'], ['acc-on', 'acc-hov'], ['send-tx', 'send'], ['send-tx', 'send-hov'], ['ink-key-tx', 'ink-key'], ['ink-key-tx', 'ink-key-hov'], ['mine-tx', 'mine'], ['pill-tx', 'pill'], ['on-fill', 'key'], ['on-fill', 'fill-green'], ['on-fill', 'fill-red'], ['on-fill', 'fill-amber'], ['on-fill', 'fill-grey'],
  ...['g', 'ground-detail', 'ground-list', 'pop', 'raise', 's1', 'acc-pale'].map((g) => ['acc-tx', g] as [string, string]),
  ['amber', 'amberbg'], ['amberlab', 'amberbg'], ['red', 'redbg'], ['green', 'greenbg'], ['ask', 'askbg'], ['needtx', 'needbg'], ['chgtx', 'chgbg'], ['lv-plan', 'askbg'], ['lv-edit', 'amberbg'], ['lv-auto', 'greenbg'], ['lv-full', 'redbg'], ['saystx', 'saysbg'], ['bot', 'botbg'], ['dhunktx', 'dhunk'], ['revtx', 'greenbg'], ['code', 's1'],
  ['red', 'g'], ['red', 'pop'], ['green', 'g'], ['amber', 'g'], ['ask', 'g'],
  // Round 28: the level's name on the effort capsule's fill, at its start, middle and end.
  ['effort-word', 'effort-1'], ['effort-word', 'effort-2'], ['effort-word', 'effort-3'],
];

import { colourRef, contrast, over, parseColour, type Rgba } from './colour';
export { contrast, over, parseColour, colourRef, type Rgba } from './colour';

const floor2 = (r: number) => (Math.floor(r * 100) / 100).toFixed(2);

/** Every reason a theme can't be used, in words an agent can act on; empty when it may be (theme.rs check). */
export function checkTheme(t: Theme): string[] {
  const out: string[] = [];
  if (t.format !== THEME_FORMAT) out.push(`format must be "${THEME_FORMAT}", not "${t.format}".`);
  if (!(t.id && [...t.id].length <= ID_CHARS && /^[a-z0-9-]+$/.test(t.id) && !t.id.startsWith('-'))) out.push(`id "${t.id}" must be 1 to ${ID_CHARS} lowercase letters, digits and dashes, not starting with a dash.`);
  const name = (t.name ?? '').trim();
  if (!name || [...name].length > NAME_CHARS || /\p{Cc}/u.test(name)) out.push(`name must be 1 to ${NAME_CHARS} characters of plain text.`);
  const known: [string, unknown, readonly string[]][] = [
    ['by', t.by, ['lumen', 'agent', 'person']],
    ['fonts.titleCase', t.fonts?.titleCase, ['none', 'upper']],
    ['density', t.density, ['compact', 'normal', 'roomy']],
    ['rules', t.rules, ['none', 'hairline']],
    ['icons', t.icons, ['solar', 'pixel', 'set']],
    ['material', t.material, ['none', 'oil']],
    ['motion', t.motion, ['normal', 'dissolve']],
  ];
  for (const [f, v, ok] of known) if (!ok.includes(v as string)) out.push(`${f} has a value this Lumen does not know; see THEMES.md for the choices.`);
  // Round 28: optional; left out, the material decides (theme/effort.ts fillMotionOf).
  if (t.fillMotion !== undefined && !(FILL_MOTIONS as readonly string[]).includes(t.fillMotion)) out.push(`fillMotion has a value this Lumen does not know; use one of ${FILL_MOTIONS.join(', ')}.`);
  out.push(...iconSetProblems(t));
  out.push(...marksProblems(t));
  out.push(...workProblems(t, TOKENS));
  out.push(...themeFoldersProblems(t.folders, (n) => APP_ICON_NAMES.includes(n)));
  out.push(...shareProblems(t as import('../themeshare/rules').ThemeShareFields));
  for (const [f, v] of [['fonts.body', t.fonts?.body], ['fonts.mono', t.fonts?.mono], ['fonts.title', t.fonts?.title]] as const) {
    if (!fontAllowed(v as string)) out.push(`${f} "${v}" is not a font Lumen ships; use one of ${SHIPPED_FONTS.join(', ')}, or a Google Fonts family by its name (letters, digits and spaces), which Lumen fetches once and keeps.`);
  }
  const r = t.shape?.radius;
  if (!(typeof r === 'number' && Number.isFinite(r) && r >= 0 && r <= 1)) out.push("shape.radius must be from 0 (square corners) to 1 (Next's roundness).");
  if (t.background) {
    if (!['none', 'dunes', 'glow', 'tide'].includes(t.background.scene) || !['quiet', 'clear'].includes(t.background.strength)) out.push('background has a scene or strength this Lumen does not know (scenes: none, dunes, glow, tide; strength: quiet, clear).');
    if (!TOKENS.has(t.background.ink)) out.push(`background.ink "${t.background.ink}" is not a token name.`);
  }
  for (const m of ['light', 'dark'] as const) {
    const own = t.modes?.[m] ?? {};
    let bad = false;
    for (const [k, v] of Object.entries(own)) {
      if (!TOKENS.has(k)) {
        out.push(`modes.${m}.${k} is not a token Lumen has (names are today's --color-* without the prefix; theme get lumen lists them).`);
        bad = true;
      } else if (typeof v !== 'string' || v.length > 64 || (parseColour(v) === null && !TOKENS.has(colourRef(v) ?? ''))) {
        out.push(`modes.${m}.${k} "${v}" is not a colour (use #rrggbb, rgb(), rgba() or var(--color-<token>)).`);
        bad = true;
      }
    }
    if (bad) continue;
    const base = BASE.modes[m];
    const g = effective(own, base, 'g');
    const page: Rgba = g ? over(g, [255, 255, 255, 1]) : [255, 255, 255, 1];
    for (const [fg, bg] of CONTRAST_PAIRS) {
      let b = effective(own, base, bg);
      let f = fg.startsWith('#') ? parseColour(fg) : effective(own, base, fg);
      if (!b || !f) continue;
      if (b[3] < 1) b = over(b, page);
      if (f[3] < 1) f = over(f, b);
      const ratio = contrast(f, b);
      if (ratio < THEME_CONTRAST) {
        const who = fg.startsWith('#') ? `the white text Lumen draws on ${bg}` : `${fg} on ${bg}`;
        out.push(`In ${m}, ${who} is ${floor2(ratio)}:1; text needs ${THEME_CONTRAST}:1 or more. Change ${fg.startsWith('#') ? bg : fg} or ${bg}.`);
      }
    }
  }
  if (t.css !== undefined && t.css !== null) out.push(...checkCss(t.css));
  return out;
}

// ---------- the stylesheet layer (theme.rs check_css) ----------

type Val = 'colour' | 'border' | 'bwidth' | 'bstyle' | 'radius' | 'shadow' | 'family' | 'weight' | 'style' | 'spacing' | 'case' | 'size' | 'leading' | 'pad';
function property(p: string): Val | null {
  if (['color', 'background-color', 'background', 'border-color', 'outline-color', 'text-decoration-color', 'caret-color', 'accent-color', 'border-top-color', 'border-right-color', 'border-bottom-color', 'border-left-color'].includes(p)) return 'colour';
  if (['border', 'border-top', 'border-right', 'border-bottom', 'border-left'].includes(p)) return 'border';
  if (['border-width', 'border-top-width', 'border-right-width', 'border-bottom-width', 'border-left-width'].includes(p)) return 'bwidth';
  if (['border-style', 'border-top-style', 'border-right-style', 'border-bottom-style', 'border-left-style'].includes(p)) return 'bstyle';
  if (['border-radius', 'border-top-left-radius', 'border-top-right-radius', 'border-bottom-left-radius', 'border-bottom-right-radius'].includes(p)) return 'radius';
  const one: Record<string, Val> = { 'box-shadow': 'shadow', 'font-family': 'family', 'font-weight': 'weight', 'font-style': 'style', 'letter-spacing': 'spacing', 'text-transform': 'case', 'font-size': 'size', 'line-height': 'leading' };
  if (one[p]) return one[p];
  if (['padding', 'padding-top', 'padding-right', 'padding-bottom', 'padding-left', 'gap', 'row-gap', 'column-gap'].includes(p)) return 'pad';
  return null;
}
function notAllowedWhy(p: string): string {
  if (['position', 'top', 'left', 'right', 'bottom', 'inset', 'margin', 'float', 'z-index', 'transform', 'translate', 'rotate', 'scale'].includes(p)) return 'a theme changes how things look, never where they are';
  if (['display', 'visibility', 'opacity', 'content', 'clip', 'clip-path', 'overflow', 'filter'].includes(p)) return 'a theme never hides or replaces anything';
  if (['pointer-events', 'cursor', 'user-select'].includes(p)) return 'a theme never changes what can be pressed';
  if (['animation', 'transition'].includes(p)) return "motion is the theme's `motion` setting, not its stylesheet";
  if (['background-image', 'list-style-image', 'border-image', 'mask'].includes(p)) return 'nothing is loaded or drawn from a picture';
  if (p.includes('width') || p.includes('height') || p.startsWith('margin')) return 'a theme never changes sizes or where things are';
  return 'it is not on the list of look properties in THEMES.md';
}
function numberUnit(v: string): [number, string] | null {
  const m = v.match(/^([+-]?[0-9.]+)(.*)$/);
  if (!m) return null;
  const n = Number(m[1]);
  return Number.isFinite(n) ? [n, m[2]] : null;
}
function lengthIn(v: string, px: [number, number], em: [number, number], pct: number | null): boolean {
  if (v === '0') return px[0] <= 0 && px[1] >= 0;
  const nu = numberUnit(v);
  if (!nu) return false;
  const [n, u] = nu;
  if (u === 'px') return n >= px[0] && n <= px[1];
  if (u === 'em' || u === 'rem') return n >= em[0] && n <= em[1];
  if (u === '%') return pct !== null && n >= 0 && n <= pct;
  return false;
}
const colourWord = (v: string) => parseColour(v) !== null || TOKENS.has(colourRef(v) ?? '') || ['currentcolor', 'inherit'].includes(v.toLowerCase());
function words(v: string): string[] {
  const out: string[] = [];
  let cur = '', depth = 0;
  for (const c of v) {
    if (c === '(') depth++;
    if (c === ')') depth--;
    if (/\s/.test(c) && depth === 0) { if (cur) out.push(cur); cur = ''; continue; }
    cur += c;
  }
  if (cur) out.push(cur);
  return out;
}
function valueOk(kind: Val, v: string): boolean {
  const w = words(v);
  const bstyle = (s: string) => ['solid', 'dashed', 'dotted', 'none'].includes(s);
  const width = (s: string) => lengthIn(s, [0, 4], [0, 0.25], null);
  const few = (n: number, f: (s: string) => boolean) => w.length > 0 && w.length <= n && w.every(f);
  switch (kind) {
    case 'colour': return w.length === 1 && colourWord(w[0]);
    case 'border': return few(3, (x) => width(x) || bstyle(x) || colourWord(x));
    case 'bwidth': return few(4, width);
    case 'bstyle': return few(4, bstyle);
    case 'radius': return few(4, (x) => lengthIn(x, [0, 24], [0, 1.5], 50));
    case 'shadow': return v === 'none';
    case 'family': return v.split(',').every((f) => {
      const n = f.trim().replace(/^['"]+|['"]+$/g, '');
      return (SHIPPED_FONTS as readonly string[]).includes(n) || ['sans-serif', 'monospace', 'system-ui', 'ui-monospace', 'serif', 'var(--font-body)', 'var(--font-mono)', 'var(--font-title)'].includes(n);
    });
    case 'weight': return v === 'normal' || v === 'bold' || (/^\d+(\.\d+)?$/.test(v) && Number(v) >= 300 && Number(v) <= 800 && Number(v) % 100 === 0);
    case 'style': return v === 'normal' || v === 'italic';
    case 'spacing': return v === 'normal' || lengthIn(v, [-1, 3], [-0.05, 0.2], null);
    case 'case': return ['none', 'uppercase', 'lowercase', 'capitalize'].includes(v);
    case 'size': return lengthIn(v, [11, 24], [0.85, 1.6], null);
    case 'leading': return v === 'normal' || (/^[0-9.]+$/.test(v) && Number(v) >= 1 && Number(v) <= 2) || lengthIn(v, [12, 32], [1, 2], null);
    case 'pad': return few(4, (x) => lengthIn(x, [0, 24], [0, 1.5], null));
  }
}
const ROOTS = [':root', ':root[data-mode="light"]', ':root[data-mode="dark"]', ':root[data-mode=light]', ':root[data-mode=dark]'];
function selectorOk(sel: string): boolean {
  const parts = sel.replace(/>/g, ' > ').split(/\s+/).filter(Boolean);
  if (!parts.length || parts[0] === '>' || parts[parts.length - 1] === '>') return false;
  let lastComb = true;
  for (let i = 0; i < parts.length; i++) {
    const p = parts[i];
    if (p === '>') { if (lastComb) return false; lastComb = true; continue; }
    lastComb = false;
    if (i === 0 && ROOTS.includes(p)) continue;
    const at = p.indexOf(':');
    const body = at >= 0 ? p.slice(0, at) : p;
    const pseudo = at >= 0 ? p.slice(at) : null;
    if (pseudo !== null && ![':hover', ':focus-visible', ':active'].includes(pseudo)) return false;
    if (!body.startsWith('.')) return false;
    const [hook, ...qs] = body.slice(1).split('.');
    if (!(CSS_HOOKS as readonly string[]).includes(hook) || !qs.every((q) => CSS_STATES.includes(q))) return false;
  }
  return true;
}

/** Every reason a stylesheet layer can't be used; empty when it may be. */
export function checkCss(css: string): string[] {
  const out: string[] = [];
  const bytes = new TextEncoder().encode(css).length;
  if (bytes > CSS_BYTES) return [`css is ${bytes} bytes; at most ${CSS_BYTES}.`];
  const lower = css.toLowerCase();
  for (const [bad, why] of [
    ['url(', 'url( loads a file; nothing is loaded'],
    ['@', '@-rules (@import, @font-face, @media...) are not allowed; a theme layer is plain rules'],
    ['\\', 'backslash escapes are not allowed'],
    ['<', '< is not allowed'],
    ['expression(', 'expression( is not allowed'],
    ['image-set(', 'pictures are not allowed'],
    ['gradient(', 'gradients are pictures; use a colour'],
  ]) if (lower.includes(bad)) out.push(`css: ${why}.`);
  if (out.length) return out;
  let text = '', rest = css;
  for (let a = rest.indexOf('/*'); a >= 0; a = rest.indexOf('/*')) {
    text += rest.slice(0, a);
    const b = rest.indexOf('*/', a + 2);
    if (b < 0) return ['css: a comment is not closed.'];
    rest = rest.slice(b + 2);
  }
  text += rest;
  let rules = 0;
  rest = text;
  for (;;) {
    const r = rest.trimStart();
    if (!r) break;
    const open = r.indexOf('{');
    if (open < 0) { out.push(`css: text after the last rule (\`${[...r].slice(0, 40).join('')}\`) is not a rule.`); break; }
    const close = r.indexOf('}', open);
    if (close < 0) { out.push("css: a rule's { is not closed."); break; }
    rules++;
    const sel = r.slice(0, open).trim();
    const body = r.slice(open + 1, close);
    if (body.includes('{')) out.push(`css rule ${rules}: rules can't be nested.`);
    const shown = [...sel].slice(0, 60).join('');
    for (const s of sel.split(',')) {
      if (!selectorOk(s.trim())) out.push(`css rule ${rules} (\`${shown}\`): \`${s.trim()}\` is not a theme hook; select only ${CSS_HOOKS.map((h) => '.' + h).join(' ')} (with .on or .sel, :hover, :focus-visible, :active), after :root or :root[data-mode="dark"].`);
    }
    for (const d0 of body.split(';')) {
      const d = d0.trim();
      if (!d) continue;
      const c = d.indexOf(':');
      if (c < 0) { out.push(`css rule ${rules} (\`${shown}\`): \`${d}\` is not property: value.`); continue; }
      const p = d.slice(0, c).trim().toLowerCase();
      let v = d.slice(c + 1).trim();
      if (v.endsWith('!important')) v = v.slice(0, -10).trim();
      const kind = property(p);
      if (!kind) out.push(`css rule ${rules} (\`${shown}\`): \`${p}\` is not allowed (${notAllowedWhy(p)}).`);
      else if (!valueOk(kind, v)) out.push(`css rule ${rules} (\`${shown}\`): \`${p}: ${v}\` is outside what a theme may set (see THEMES.md, "The stylesheet layer").`);
    }
    rest = r.slice(close + 1);
    if (rules > CSS_RULES) { out.push(`css has more than ${CSS_RULES} rules.`); break; }
  }
  return out;
}

// Round 17: an approved icon set (as the engine's theme.rs: ICON_SETS, app_icon_names, icon_name_ok). Whole coverage
// is the engine's to judge (it fetches the set); here, the set's name and the map's names.
import ICON_TABLE from '../../../tools/pixel-icons.json';
export const ICON_SETS = ['tabler', 'lucide', 'mdi', 'material-symbols', 'ph', 'heroicons', 'carbon', 'iconoir', 'bi', 'fluent', 'mingcute', 'pixelarticons'] as const;
/** Every icon name the app draws. */
export const APP_ICON_NAMES: readonly string[] = Object.keys((ICON_TABLE as { map: Record<string, string> }).map);
export const iconNameOk = (n: string) => typeof n === 'string' && n.length > 0 && n.length <= 64 && /^[a-z0-9]+(-[a-z0-9]+)*$/.test(n);
function iconSetProblems(t: Partial<Theme>): string[] {
  const out: string[] = [];
  const s = (t as { iconSet?: { set: string; map?: Record<string, string> } }).iconSet;
  if (t.icons === 'set' && !s) out.push('icons "set" needs iconSet: {set, map}.');
  else if (t.icons === 'set' && s) {
    if (!(ICON_SETS as readonly string[]).includes(s.set)) out.push(`iconSet.set "${s.set}" is not an approved icon set; use one of ${ICON_SETS.join(', ')}.`);
    const map = s.map ?? {};
    if (Object.keys(map).length > APP_ICON_NAMES.length) out.push('iconSet.map has more names than Lumen has icons.');
    const badK = Object.keys(map).filter((k) => !APP_ICON_NAMES.includes(k)).slice(0, 10);
    if (badK.length) out.push(`iconSet.map names icons Lumen does not have: ${badK.join(', ')}.`);
    const badV = Object.values(map).filter((v) => !iconNameOk(v)).slice(0, 10);
    if (badV.length) out.push(`iconSet.map gives names no icon set has (lower case, digits and dashes): ${badV.join(', ')}.`);
  } else if (s) out.push('iconSet is only for icons "set".');
  return out;
}
