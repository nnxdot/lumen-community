// THEMES.md, "Live repaint": a theme put on the page with no reload and no flash. A theme becomes a Compiled look
// (compile.ts): attributes on <html> (data-look, and the contract's data-look-icons, -material, -motion, -rules,
// -title-case, -density, with data-look-square for square corners) and one stylesheet, `<style id="lumen-look">`,
// holding its colours for each mode (data-mode), its fonts and corners as custom properties, and its checked css layer.
// Next is the empty stylesheet: today's own CSS is its look. The look last shown is kept in the browser's storage so
// static/accent.js puts it on before the first paint.

export interface Compiled {
  id: string;
  version: number;
  /** Attribute suffixes on <html>: `look` is data-look, `square` data-look-square, any other data-look-<name>. */
  attrs: Record<string, string>;
  css: string;
}

export const LOOK_KEY = 'lumen.look';
export const THEME_DEFAULT = 'lumen';

/** A theme as read from a file: `background: null` (a built-in file's none) left out, as the engine writes it. */
export function normal<T extends { background?: unknown; css?: string }>(t: T): T {
  const out = { ...t };
  if (out.background === null) delete out.background;
  if (out.css === '') delete out.css;
  return out;
}
const ATTRS = ['look', 'icons', 'material', 'motion', 'fill-motion', 'rules', 'title-case', 'density', 'square', 'work-line', 'work-line-shape', 'work-glow', 'work-glow-shape'];
const attrName = (k: string) => (k === 'look' ? 'data-look' : `data-look-${k}`);

/** Next as a compiled look: the attributes alone. */
export const NEXT: Compiled = {
  id: 'lumen',
  version: 1,
  attrs: { look: 'lumen', icons: 'solar', material: 'none', motion: 'normal', 'fill-motion': 'sheen', rules: 'none', 'title-case': 'none', density: 'normal' },
  css: '',
};

let shown: Compiled | null = null;

/** The look on the page now (Next until another is put on). Round 23 (lane nightstart): at start, before anything was
 *  put on, the kept look when static/accent.js put it on (its id on the root), so the first decision compares the
 *  wanted look with what is really showing and a look that is the same is not taken off and put on again. */
export function lookNow(): Compiled {
  if (shown) return shown;
  const kept = typeof document === 'undefined' ? null : keptLook();
  return kept && document.documentElement.getAttribute('data-look') === kept.id ? kept : NEXT;
}

/** Puts a compiled look on the page at once and keeps it for the next start (`keep`: after it passed its check). */
export function putLook(c: Compiled, keep = true) {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  for (const k of ATTRS) {
    const v = c.attrs[k];
    if (v === undefined) root.removeAttribute(attrName(k));
    else if (root.getAttribute(attrName(k)) !== v) root.setAttribute(attrName(k), v);
  }
  let s = document.getElementById('lumen-look') as HTMLStyleElement | null;
  if (c.css) {
    if (!s) {
      s = document.createElement('style');
      s.id = 'lumen-look';
    }
    if (s.textContent !== c.css) s.textContent = c.css;
    // Last in the head, after the app's own stylesheets: at the same weight the theme's layer wins.
    if (s !== document.head.lastElementChild) document.head.appendChild(s);
  } else s?.remove();
  shown = c;
  if (keep) {
    try {
      if (c.id === NEXT.id && !c.css) localStorage.removeItem(LOOK_KEY);
      else localStorage.setItem(LOOK_KEY, JSON.stringify(c));
    } catch {
      /* storage refused: the next start shows Next first */
    }
  }
}

/** Round 23 (lane nightstart): whether the look kept from the last start stays on as it is rather than a fallback
 *  going on: the wanted theme isn't known here yet (a custom one synced from the computer, before the engine's list
 *  has come), it is the kept look and the one showing, and nothing asked for Next (a safe start, the reset key). */
export function holdsKept(w: { wantedId: string; known: boolean; listed: boolean; safe: boolean; force: boolean; keptId: string | null; showingId: string }): boolean {
  return !w.known && !w.listed && !w.safe && !w.force && w.keptId === w.wantedId && w.showingId === w.wantedId;
}

/** The look kept from the last start, if any. */
export function keptLook(): Compiled | null {
  try {
    const v = JSON.parse(localStorage.getItem(LOOK_KEY) || 'null') as Compiled | null;
    return v && typeof v.id === 'string' && v.attrs ? v : null;
  } catch {
    return null;
  }
}
