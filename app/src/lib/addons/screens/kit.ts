// Round 19, lane addons-screens, Amendment 1 (Sam, 2026-12-02: "make sure all addon ui adhere to the currently applied
// theme"): the theme kit every add-on frame gets before its own styles. `lumen.css` is the applied theme read from
// the app's own root as it is drawn now: every colour token for the current mode with the app's names (--color-*),
// friendly names beside them (--background, --foreground, …), the fonts (--font-sans, --font-mono, --font-title) with
// their faces as data: URLs of the fonts the app already has (the frame never fetches one), --radius, the density's
// spacing, the rule weight and the motion; then base styles so plain HTML already looks like Lumen. The icons are the
// current set's own drawings for every Lumen icon name (Phosphor's pixel squares under Phosphor). Built when a frame
// opens and again when the look changes; nothing runs in between.
import type { App } from '../../state/app.svelte';
import { BASE } from '../../theme/base';
import { ICONS, VIEWS } from '../../ui/icons';
import { pixelBox, pixelPath } from '../../phosphor/look.svelte';
import { setGlyph } from '../../theme/iconset.svelte';

export interface Kit {
  /** The whole of lumen.css. */
  css: string;
  /** §5 lumen.theme: the mode and the tokens (the same as the CSS variables). */
  theme: { mode: 'light' | 'dark'; name: string; tokens: Record<string, string> };
  /** Which icon drawings these are (a frame is sent new ones only when this changes). */
  iconKey: string;
}

/** The colour tokens' names, Next's own list (every theme's left-out tokens fall back to Next's). */
const COLOURS = Object.keys(BASE.modes.light);
/** Friendly names an add-on may use, each one of the app's tokens. */
const FRIENDLY: Record<string, string> = {
  '--background': '--color-ground-detail',
  '--foreground': '--color-tx',
  '--card': '--color-chosen',
  '--muted': '--color-m1',
  '--faint': '--color-m2',
  '--soft': '--color-s1',
  '--soft-2': '--color-s2',
  '--hover': '--color-hov',
  '--border': '--color-line',
  '--rule': '--color-rule',
  '--control': '--color-ctl',
  '--accent': '--color-acc',
  '--accent-hover': '--color-acc-hov',
  '--accent-foreground': '--color-acc-on',
  '--accent-text': '--color-acc-tx',
  '--accent-pale': '--color-acc-pale',
  '--ok': '--color-green',
  '--ok-bg': '--color-greenbg',
  '--warn': '--color-amber',
  '--warn-bg': '--color-amberbg',
  '--bad': '--color-red',
  '--bad-bg': '--color-redbg',
  '--info': '--color-blue',
  '--info-bg': '--color-askbg',
  '--focus': '--color-blue',
  '--code-bg': '--color-s1',
  '--pop': '--color-pop',
};

/** The first family of a font stack, unquoted. */
const firstFamily = (stack: string) => stack.split(',')[0]?.trim().replace(/^['"]|['"]$/g, '') ?? '';
const clean = (v: string) => v.replace(/[<>{};\\]/g, '').trim();

// ---------- fonts: the app's own faces as data: URLs, read once per family ----------
const faces = new Map<string, Promise<string>>();
const SHIPPED = new Set(['Figtree', 'JetBrains Mono', 'Silkscreen']);

function b64(buf: ArrayBuffer): string {
  const u = new Uint8Array(buf);
  let s = '';
  for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000));
  return btoa(s);
}
const mimeOf = (url: string) => (/\.woff2(\?|$)/i.test(url) ? 'font/woff2' : /\.woff(\?|$)/i.test(url) ? 'font/woff' : /\.otf(\?|$)/i.test(url) ? 'font/otf' : 'font/ttf');

/** Every @font-face the app's own stylesheets give `family`. */
function rulesFor(family: string): CSSFontFaceRule[] {
  const out: CSSFontFaceRule[] = [];
  const walk = (rules: CSSRuleList) => {
    for (const r of Array.from(rules)) {
      if (r instanceof CSSFontFaceRule) {
        if (firstFamily(r.style.getPropertyValue('font-family')) === family) out.push(r);
      } else if ('cssRules' in r && (r as CSSGroupingRule).cssRules) walk((r as CSSGroupingRule).cssRules);
      else if (r instanceof CSSImportRule && r.styleSheet) {
        try {
          walk(r.styleSheet.cssRules);
        } catch {
          /* not ours */
        }
      }
    }
  };
  for (const sh of Array.from(document.styleSheets)) {
    try {
      walk(sh.cssRules);
    } catch {
      /* a sheet from elsewhere: not ours to read */
    }
  }
  return out;
}

async function shippedFaces(family: string): Promise<string> {
  const out: string[] = [];
  for (const r of rulesFor(family)) {
    const src = r.style.getPropertyValue('src');
    const m = /url\(\s*['"]?([^'")]+)['"]?\s*\)/.exec(src);
    if (!m) continue;
    const href = new URL(m[1], r.parentStyleSheet?.href ?? location.href).href;
    if (!/^(https?:|tauri:|asset:|blob:|data:)/.test(href) || (/^https?:/.test(href) && new URL(href).origin !== location.origin)) continue;
    try {
      const buf = await (await fetch(href)).arrayBuffer();
      const desc = ['font-weight', 'font-style', 'unicode-range', 'font-display']
        .map((k) => [k, clean(r.style.getPropertyValue(k))] as const)
        .filter(([, v]) => v)
        .map(([k, v]) => `${k}:${v};`)
        .join('');
      out.push(`@font-face{font-family:'${family}';src:url(data:${mimeOf(href)};base64,${b64(buf)});${desc}}`);
    } catch {
      /* the frame falls back to the next font of the stack */
    }
  }
  return out.join('\n');
}

async function webFaces(app: App, family: string): Promise<string> {
  if (!app.has('themes') || !/^[A-Za-z][A-Za-z0-9 ]{0,39}$/.test(family)) return '';
  try {
    const r = (await app.engine.call('theme.font', { family })) as { faces: { data: string; weight?: string; style?: string; unicodeRange?: string }[] };
    return r.faces
      .slice(0, 16)
      .map((f) => {
        const data = f.data.replace(/-/g, '+').replace(/_/g, '/');
        return `@font-face{font-family:'${family}';src:url(data:font/woff2;base64,${data});font-weight:${clean(f.weight || '400')};font-style:${clean(f.style || 'normal')};${f.unicodeRange ? `unicode-range:${clean(f.unicodeRange)};` : ''}}`;
      })
      .join('\n');
  } catch {
    return '';
  }
}

function facesOf(app: App, family: string): Promise<string> {
  let p = faces.get(family);
  if (!p) {
    p = SHIPPED.has(family) ? shippedFaces(family) : webFaces(app, family);
    faces.set(family, p);
  }
  return p;
}

// ---------- icons ----------
let more: Promise<unknown> | null = null;
const attr = (s: string) => s.replace(/[<>"&]/g, '');
/** One icon's drawing as the app draws it now (Icon.svelte's three kinds), at 16 px, in the text's colour. */
export function iconSvg(name: string, size = 16): string | null {
  const px = pixelPath(name);
  if (px) return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${pixelBox(size).view}" width="${size}" height="${size}" aria-hidden="true"><path d="${attr(px)}" fill="currentColor" shape-rendering="crispEdges"/></svg>`;
  const sg = setGlyph(name);
  if (sg) return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${sg.width} ${sg.height}" width="${size}" height="${size}" aria-hidden="true">${sg.body}</svg>`;
  const b = ICONS[name];
  if (b === undefined) return null;
  const lu = name.startsWith('pj-');
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${VIEWS[name] ?? '0 0 24 24'}" width="${size}" height="${size}" aria-hidden="true"${lu ? ' fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"' : ''}>${lu ? b : `<g fill="currentColor" stroke="none">${b}</g>`}</svg>`;
}
/** Every Lumen icon name, the whole set (the rest of the icons are loaded first). */
export async function iconMap(): Promise<Record<string, string>> {
  more ??= import('../../ui/icons-more');
  await more;
  const out: Record<string, string> = {};
  for (const n of Object.keys(ICONS)) {
    const s = iconSvg(n);
    if (s) out[n] = s;
  }
  return out;
}
export const iconKeyNow = () => {
  const r = document.documentElement;
  return `${r.getAttribute('data-look-icons') ?? 'solar'}|${r.getAttribute('data-phos-px') ?? ''}|${r.getAttribute('data-look') ?? ''}`;
};

// ---------- the kit ----------
const DENSITY: Record<string, number> = { compact: 0.875, normal: 1, roomy: 1.125 };

/** The applied theme as it is drawn now. */
export async function buildKit(app: App): Promise<Kit> {
  const r = document.documentElement;
  const cs = getComputedStyle(r);
  const read = (n: string) => clean(cs.getPropertyValue(n));
  const mode: 'light' | 'dark' = r.getAttribute('data-theme') === 'dark' || r.getAttribute('data-mode') === 'dark' ? 'dark' : 'light';
  const tokens: Record<string, string> = {};
  for (const k of COLOURS) {
    const v = read(`--color-${k}`);
    if (v) tokens[`--color-${k}`] = v;
  }
  for (const [f, t] of Object.entries(FRIENDLY)) if (tokens[t]) tokens[f] = `var(${t})`;
  const body = read('--font-body') || read('--font-sans') || "'Figtree', system-ui, sans-serif";
  const mono = read('--font-mono') || "'JetBrains Mono', ui-monospace, monospace";
  const title = read('--font-title') || body;
  // Amendment 2 (6): the app's own names: --font-sans (body), --font-mono, --font-title.
  tokens['--font-sans'] = body;
  tokens['--font-mono'] = mono;
  tokens['--font-title'] = title;
  const scale = Math.max(0, Math.min(1, Number(read('--radius-scale') || '1') || 0));
  tokens['--radius-scale'] = String(scale);
  tokens['--radius'] = `${+(6 * scale).toFixed(2)}px`;
  tokens['--radius-sm'] = `${+(4 * scale).toFixed(2)}px`;
  tokens['--radius-lg'] = `${+(10 * scale).toFixed(2)}px`;
  tokens['--radius-pill'] = scale ? '999px' : '0px';
  const d = DENSITY[r.getAttribute('data-look-density') ?? 'normal'] ?? 1;
  tokens['--space'] = `${8 * d}px`;
  tokens['--space-s'] = `${4 * d}px`;
  tokens['--space-l'] = `${16 * d}px`;
  const rules = r.getAttribute('data-look-rules') ?? 'none';
  tokens['--rule-width'] = rules === 'strong' ? '2px' : '1px';
  const reduced = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  const motion = reduced ? 'none' : (r.getAttribute('data-look-motion') ?? 'normal');
  tokens['--motion'] = motion;
  tokens['--duration'] = motion === 'none' || motion === 'dissolve' ? '0ms' : '150ms';
  tokens['--ease'] = 'cubic-bezier(0.23, 1, 0.32, 1)';
  tokens['--title-case'] = r.getAttribute('data-look-title-case') === 'upper' ? 'uppercase' : 'none';
  tokens['--text'] = '14px';
  tokens['--text-small'] = '12.5px';
  tokens['--line-height'] = '1.5';
  const fams = [...new Set([body, mono, title].map(firstFamily).filter(Boolean))];
  const fontCss = (await Promise.all(fams.map((f) => facesOf(app, f)))).filter(Boolean).join('\n');
  const vars = Object.entries(tokens)
    .map(([k, v]) => `${k}:${v};`)
    .join('');
  const css = `${fontCss}\n:root{${vars}color-scheme:${mode};}\n${BASE_CSS}`;
  return { css, theme: { mode, name: r.getAttribute('data-look') ?? 'lumen', tokens }, iconKey: iconKeyNow() };
}

/** Plain HTML looks like Lumen: every element an add-on is likely to write, from the tokens only. */
export const BASE_CSS = `
*,*::before,*::after{box-sizing:border-box}
html{-webkit-text-size-adjust:100%;text-size-adjust:100%}
body{margin:0;padding:var(--space-l);background:var(--background);color:var(--foreground);font:var(--text)/var(--line-height) var(--font-sans);-webkit-font-smoothing:antialiased}
h1,h2,h3,h4,h5,h6{font-family:var(--font-title);text-transform:var(--title-case);color:var(--foreground);margin:0 0 var(--space);line-height:1.25;font-weight:650}
h1{font-size:20px}h2{font-size:17px}h3{font-size:15px}h4,h5,h6{font-size:14px}
p{margin:0 0 var(--space)}
small,.muted{color:var(--muted)}
a{color:var(--accent-text);text-decoration:underline;text-underline-offset:2px}
hr{border:0;border-top:var(--rule-width) solid var(--rule);margin:var(--space-l) 0}
ul,ol{margin:0 0 var(--space);padding-left:22px}
li::marker{color:var(--muted)}
code,kbd,samp,pre{font-family:var(--font-mono);font-size:12.5px}
code{background:var(--code-bg);padding:1px 4px;border-radius:var(--radius-sm)}
pre{background:var(--code-bg);padding:var(--space);border-radius:var(--radius);overflow:auto;margin:0 0 var(--space);border:var(--rule-width) solid var(--border)}
pre code{background:none;padding:0}
kbd{border:var(--rule-width) solid var(--border);border-bottom-width:2px;border-radius:var(--radius-sm);padding:0 4px;background:var(--card)}
blockquote{margin:0 0 var(--space);padding-left:12px;border-left:2px solid var(--border);color:var(--muted)}
table{border-collapse:collapse;width:100%;margin:0 0 var(--space);font-size:13px}
th,td{text-align:left;padding:6px 8px;border-bottom:var(--rule-width) solid var(--rule)}
th{font-weight:600;color:var(--muted)}
button,input,select,textarea{font:inherit;color:inherit;margin:0}
button{appearance:none;-webkit-appearance:none;display:inline-flex;align-items:center;justify-content:center;gap:6px;height:30px;padding:0 12px;border:var(--rule-width) solid var(--border);border-radius:var(--radius);background:var(--card);color:var(--foreground);font-size:13px;font-weight:550;cursor:pointer;transition:background-color var(--duration) var(--ease)}
button.primary,button[type=submit],button[data-primary]{background:var(--accent);border-color:var(--accent);color:var(--accent-foreground)}
button.danger{background:var(--bad-bg);border-color:var(--bad-bg);color:var(--bad)}
button:disabled{opacity:.45;cursor:default}
@media (hover:hover) and (pointer:fine){button:not(:disabled):hover{background:var(--hover)}button.primary:not(:disabled):hover,button[type=submit]:not(:disabled):hover,button[data-primary]:not(:disabled):hover{background:var(--accent-hover);border-color:var(--accent-hover)}}
@media (pointer:coarse){button{min-height:44px}}
input:not([type=checkbox]):not([type=radio]):not([type=range]),select,textarea{appearance:none;-webkit-appearance:none;width:100%;min-height:30px;padding:5px 9px;border:var(--rule-width) solid var(--border);border-radius:var(--radius);background:var(--card);color:var(--foreground);font-size:13px}
textarea{min-height:72px;resize:vertical;line-height:1.45}
select{padding-right:28px;background-image:linear-gradient(45deg,transparent 50%,var(--muted) 50%),linear-gradient(135deg,var(--muted) 50%,transparent 50%);background-position:calc(100% - 15px) 50%,calc(100% - 10px) 50%;background-size:5px 5px;background-repeat:no-repeat}
::placeholder{color:var(--faint)}
input[type=checkbox],input[type=radio]{appearance:none;-webkit-appearance:none;width:16px;height:16px;border:var(--rule-width) solid var(--control);background:var(--card);vertical-align:-3px;margin:0 6px 0 0;display:inline-grid;place-content:center;cursor:pointer}
input[type=checkbox]{border-radius:var(--radius-sm)}
input[type=radio]{border-radius:var(--radius-pill)}
input[type=checkbox]:checked,input[type=radio]:checked{background:var(--accent);border-color:var(--accent)}
input[type=checkbox]:checked::after{content:'';width:8px;height:4px;border:2px solid var(--accent-foreground);border-top:0;border-right:0;transform:translateY(-1px) rotate(-45deg)}
input[type=radio]:checked::after{content:'';width:6px;height:6px;border-radius:var(--radius-pill);background:var(--accent-foreground)}
input[type=range]{accent-color:var(--accent)}
label{color:var(--foreground)}
details{border:var(--rule-width) solid var(--border);border-radius:var(--radius);padding:6px 10px;margin:0 0 var(--space);background:var(--card)}
summary{cursor:pointer;font-weight:600}
progress,meter{appearance:none;-webkit-appearance:none;width:100%;height:6px;border:0;border-radius:var(--radius-pill);background:var(--soft-2);overflow:hidden}
progress::-webkit-progress-bar{background:var(--soft-2)}
progress::-webkit-progress-value{background:var(--accent);border-radius:var(--radius-pill)}
progress::-moz-progress-bar{background:var(--accent)}
meter::-webkit-meter-bar{background:var(--soft-2);border:0}
meter::-webkit-meter-optimum-value{background:var(--ok)}
:focus{outline:none}
:focus-visible{outline:2px solid var(--focus);outline-offset:2px}
::selection{background:var(--accent-pale);color:var(--foreground)}
html{scrollbar-color:var(--control) transparent;scrollbar-width:thin}
::-webkit-scrollbar{width:10px;height:10px}
::-webkit-scrollbar-thumb{background:var(--control);border:3px solid transparent;background-clip:padding-box;border-radius:var(--radius-pill)}
::-webkit-scrollbar-track{background:transparent}
lumen-icon{display:inline-flex;width:16px;height:16px;vertical-align:-3px;color:inherit}
lumen-icon svg{width:100%;height:100%}
img,svg,video,canvas{max-width:100%}
`;
