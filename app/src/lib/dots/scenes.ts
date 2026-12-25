// The scenes as fields of darkness (0 = paper, 1 = all ink) over the window, and the ordered dither that turns a field
// into dots in two inks: Bayer 8x8, one cell per 3 CSS px (paint.ts). The numbers are the drawing's
// (lumen-next-drawings/r15-dither/source/shoot.mjs: hills, glow, tide, the photo path and make()).

export const BAYER8 = [0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60, 28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15, 47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21];

export type Field = (u: number, v: number) => number;
const clamp = (x: number) => (x < 0 ? 0 : x > 1 ? 1 : x);

/** Dunes: a sky with a low sun and three rows of hills (the drawing's "hills"). */
export const dunes: Field = (u, v) => {
  const sun = Math.max(0, 1 - Math.hypot((u - 0.72) * 1.6, v - 0.3) / 0.16);
  let d = 0.1 + 0.18 * v - 0.35 * sun;
  const h1 = 0.52 + 0.06 * Math.sin(u * 5.2 + 1) + 0.03 * Math.sin(u * 13 + 2);
  const h2 = 0.64 + 0.05 * Math.sin(u * 7.1 + 4) + 0.02 * Math.sin(u * 19);
  const h3 = 0.8 + 0.04 * Math.sin(u * 3.3 + 0.5) + 0.02 * Math.sin(u * 23 + 1);
  if (v > h1) d = 0.42 + 0.15 * (v - h1);
  if (v > h2) d = 0.6 + 0.15 * (v - h2);
  if (v > h3) d = 0.8;
  return clamp(d);
};
/** Glow: light from the top right corner, fading out. */
export const glow: Field = (u, v) => Math.max(0, 0.75 - Math.hypot((u - 0.85) * 1.3, (v - 0.05) * 1.1) * 1.1) + 0.04;
/** Tide: bands of waves, fuller toward the bottom. */
export const tide: Field = (u, v) => {
  const w = 0.5 + 0.5 * Math.sin((v * 9 + Math.sin(u * 4) * 0.8) * Math.PI);
  return 0.08 + 0.55 * Math.pow(w, 3) * (0.4 + 0.6 * v);
};
export const FIELDS: Record<'dunes' | 'glow' | 'tide', Field> = { dunes, glow, tide };

/** A picture's field for a grid of cw x ch cells: cover-cropped, by brightness, inverted in light mode only (dark
 *  mode puts ink where the picture is bright, light mode where it is dark), as the drawings do. */
export function pictureField(img: CanvasImageSource & { width: number; height: number }, cw: number, ch: number, dark: boolean): Field {
  const c = document.createElement('canvas');
  c.width = cw;
  c.height = ch;
  const x = c.getContext('2d', { willReadFrequently: true })!;
  const sc = Math.max(cw / img.width, ch / img.height);
  x.drawImage(img, (cw - img.width * sc) / 2, (ch - img.height * sc) / 2, img.width * sc, img.height * sc);
  const px = x.getImageData(0, 0, cw, ch).data;
  c.width = c.height = 0;
  const lift = dark ? 0.18 : 0.25;
  const d = new Float32Array(cw * ch);
  for (let i = 0, k = 0; i < d.length; i++, k += 4) {
    const l = (0.2126 * px[k] + 0.7152 * px[k + 1] + 0.0722 * px[k + 2]) / 255;
    d[i] = clamp(((dark ? l : 1 - l) - lift) * 1.6);
  }
  return (u, v) => d[Math.min(ch - 1, Math.floor(v * ch)) * cw + Math.min(cw - 1, Math.floor(u * cw))];
}

export type RGB = readonly [number, number, number];

/** The field as dots: an image of cw x ch pixels, each the ink or the paper. */
export function dither(cw: number, ch: number, f: Field, ink: RGB, paper: RGB): ImageData {
  const im = new ImageData(cw, ch);
  const o = im.data;
  for (let j = 0, k = 0; j < ch; j++) {
    const row = (j & 7) * 8;
    const v = j / ch;
    for (let i = 0; i < cw; i++, k += 4) {
      const on = f(i / cw, v) * 64 > BAYER8[row + (i & 7)] + 0.5;
      const c = on ? ink : paper;
      o[k] = c[0];
      o[k + 1] = c[1];
      o[k + 2] = c[2];
      o[k + 3] = 255;
    }
  }
  return im;
}

export const mix = (a: RGB, b: RGB, t: number): RGB => [Math.round(a[0] + (b[0] - a[0]) * t), Math.round(a[1] + (b[1] - a[1]) * t), Math.round(a[2] + (b[2] - a[2]) * t)];

/** Round 17: a picture's field drawn in a scene's way (prefs.ts STYLES): Lake's plain dots by brightness; Dunes' flat
 *  bands (the brightness in four steps, as the hills are); Glow's light from the top right, fading out; Tide's bands of
 *  waves across it. */
export function styled(f: Field, style: string): Field {
  if (style === 'dunes') return (u, v) => Math.round(f(u, v) * 4) / 4;
  if (style === 'glow') return (u, v) => clamp(f(u, v) * (0.3 + 1.1 * glow(u, v)));
  if (style === 'tide') return (u, v) => clamp(f(u, v) * (0.35 + 0.65 * (0.5 + 0.5 * Math.sin((v * 9 + Math.sin(u * 4) * 0.8) * Math.PI))));
  return f;
}
