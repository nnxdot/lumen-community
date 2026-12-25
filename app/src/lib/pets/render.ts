// Round 24, lane pets: a pet's 12 x 10 grid drawn as one small SVG. Each cell is a 1 x 1 rect whose class names its
// letter (`pa` body, `ps` shade, `pc` cheek, `pd` shadow, `pk` dark, `pw` light); pets.css fills them from custom
// properties: the pet's palette (data) or, tinted, its agent's colour token, and the theme's own tokens for the rest.
// Runs of one letter in a row are joined into one rect, so a pet is about 40 rects, not 120.
import { COLS, ROWS } from './sprites';

const CLASS: Record<string, string> = { a: 'pa', s: 'ps', c: 'pc', d: 'pd', k: 'pk', w: 'pw' };

export interface Run {
  x: number;
  y: number;
  w: number;
  cls: string;
}

/** The runs of one letter along each row (`.` and anything unknown are left empty). */
export function runs(grid: readonly string[]): Run[] {
  const out: Run[] = [];
  for (let y = 0; y < Math.min(grid.length, ROWS); y++) {
    const row = grid[y];
    let x = 0;
    while (x < Math.min(row.length, COLS)) {
      const ch = row[x];
      let w = 1;
      while (x + w < Math.min(row.length, COLS) && row[x + w] === ch) w++;
      if (CLASS[ch]) out.push({ x, y, w, cls: CLASS[ch] });
      x += w;
    }
  }
  return out;
}

/** The grid as SVG markup (the inside of a `viewBox="0 0 12 10"`): only rects, classes and numbers. */
export function svgBody(grid: readonly string[]): string {
  return runs(grid)
    .map((r) => `<rect x="${r.x}" y="${r.y}" width="${r.w}" height="1" class="${r.cls}"/>`)
    .join('');
}
