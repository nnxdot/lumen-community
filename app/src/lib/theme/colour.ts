// THEMES.md: the colour arithmetic the theme checks and the live check share (format.ts re-exports it): reading a CSS
// colour as theme.rs does, drawing one over another, and contrast. Small, with no theme file in it, so the live check
// loads it without Next's file.
export type Rgba = [number, number, number, number];

function mix(m: string): Rgba | null {
  const parts: string[] = [];
  let depth = 0, cur = '';
  for (const c of m) {
    if (c === '(') depth++;
    else if (c === ')') depth--;
    else if (c === ',' && depth === 0) { parts.push(cur); cur = ''; continue; }
    cur += c;
  }
  parts.push(cur);
  if (parts.length !== 3 || parts[0].trim() !== 'in srgb') return null;
  const side = (s: string): [Rgba, number | null] | null => {
    s = s.trim();
    const at = s.lastIndexOf(' ');
    if (at > 0 && s.endsWith('%')) {
      const n = Number(s.slice(at + 1, -1));
      if (!Number.isFinite(n) || n < 0 || n > 100) return null;
      const c = parseColour(s.slice(0, at));
      return c ? [c, n / 100] : null;
    }
    const c = parseColour(s);
    return c ? [c, null] : null;
  };
  const a = side(parts[1]), b = side(parts[2]);
  if (!a || !b) return null;
  let pa: number, pb: number;
  if (a[1] !== null && b[1] !== null) { if (a[1] + b[1] <= 0) return null; pa = a[1] / (a[1] + b[1]); pb = b[1] / (a[1] + b[1]); }
  else if (a[1] !== null) { pa = a[1]; pb = 1 - pa; }
  else if (b[1] !== null) { pb = b[1]; pa = 1 - pb; }
  else { pa = 0.5; pb = 0.5; }
  const alpha = a[0][3] * pa + b[0][3] * pb;
  if (alpha <= 0) return [0, 0, 0, 0];
  const ch = (i: number) => (a[0][i] * a[0][3] * pa + b[0][i] * b[0][3] * pb) / alpha;
  return [ch(0), ch(1), ch(2), alpha];
}

/** A CSS colour a theme may give (theme.rs parse_colour). */
export function parseColour(v: string): Rgba | null {
  v = v.trim();
  if (v.toLowerCase() === 'transparent') return [0, 0, 0, 0];
  if (v.startsWith('#')) {
    let h = v.slice(1);
    if (!/^[0-9a-fA-F]+$/.test(h)) return null;
    if (h.length === 3 || h.length === 4) h = [...h].map((c) => c + c).join('');
    else if (h.length !== 6 && h.length !== 8) return null;
    const n = (i: number) => parseInt(h.slice(i, i + 2), 16);
    return [n(0), n(2), n(4), h.length === 8 ? n(6) / 255 : 1];
  }
  const lower = v.toLowerCase();
  if (lower.startsWith('color-mix(') && lower.endsWith(')')) return mix(lower.slice(10, -1));
  const m = lower.match(/^rgba?\((.*)\)$/);
  if (!m) return null;
  const parts = m[1].split(/[\s,/]+/).filter(Boolean);
  if (parts.length !== 3 && parts.length !== 4) return null;
  const out: Rgba = [0, 0, 0, 1];
  for (let i = 0; i < parts.length; i++) {
    const p = parts[i];
    const pct = p.endsWith('%');
    if (!/^[+-]?(\d+\.?\d*|\.\d+)%?$/.test(p)) return null;
    const n = Number(pct ? p.slice(0, -1) : p);
    out[i] = i < 3 ? (pct ? n * 2.55 : n) : pct ? n / 100 : n;
  }
  return out.slice(0, 3).every((c) => c >= 0 && c <= 255) && out[3] >= 0 && out[3] <= 1 ? out : null;
}

/** `var(--color-x)` → `x`. */
export function colourRef(v: string): string | null {
  const m = v.trim().match(/^var\(\s*--color-([a-z0-9-]+)\s*\)$/);
  return m ? m[1] : null;
}

const lum = (c: Rgba) => {
  const f = (x: number) => ((x /= 255) <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4);
  return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
};
export const over = (top: Rgba, under: Rgba): Rgba => [top[0] * top[3] + under[0] * (1 - top[3]), top[1] * top[3] + under[1] * (1 - top[3]), top[2] * top[3] + under[2] * (1 - top[3]), 1];
export function contrast(a: Rgba, b: Rgba): number {
  const x = lum(a), y = lum(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

