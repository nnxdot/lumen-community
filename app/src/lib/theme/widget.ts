import { contrast, over, parseColour, type Rgba } from './colour';

// The launcher can't read CSS. Send only opaque, rounded RGB values and check the
// rounded colours again before replacing the native widget's whole palette.
export function widgetPalette(read: (name: string) => string): number[] | null {
  const color = (name: string) => parseColour(read('--color-' + name));
  const round = (c: Rgba): Rgba => [Math.round(c[0]), Math.round(c[1]), Math.round(c[2]), 1];
  const g = color('g');
  if (!g || g[3] !== 1) return null;
  const background = round(g);
  const colors = [background];
  for (const token of ['tx','m1','acc-tx']) {
    const text = color(token);
    if (!text) return null;
    const painted = round(over(text, background));
    if (contrast(painted, background) < 4.5) return null;
    colors.push(painted);
  }
  return colors.map(([r,g,b]) => (r << 16) | (g << 8) | b);
}
