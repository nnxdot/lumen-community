import { BASE, effective } from '../theme/base';
import { contrast, parseColour, type Rgba } from '../theme/colour';

type Mode = 'light' | 'dark';
function mix(a: Rgba, b: Rgba, weight: number): Rgba {
  const channel = (i: number) => Math.round(a[i] + weight * (b[i] - a[i]));
  return [channel(0), channel(1), channel(2), 1];
}
const hex = (rgba: Rgba) => '#' + rgba.slice(0, 3).map(n => n.toString(16).padStart(2, '0')).join('');

// A patch supplies one hue per mode. Buttons and links need different shades of that hue.
// Check the rounded colours the browser will actually paint. Never change theme validation.
export function liveAccent(value: string, mode: Mode) {
  if (!/^#[0-9a-f]{6}$/i.test(value)) return '';
  const base = BASE.modes[mode];
  const color = (name: string) => effective({}, base, name)!;
  const paint = parseColour(value)!;
  const light = parseColour(BASE.modes.light['acc-on'])!;
  const dark = parseColour(BASE.modes.light.tx)!;
  const inverse = contrast(light, paint) >= contrast(dark, paint) ? light : dark;
  const away = inverse === light ? dark : light;
  const tint = (to: Rgba, ok: (c: Rgba) => boolean) => {
    for (let step = 0; step <= 100; step++) {
      const candidate = mix(paint, to, step / 100);
      if (ok(candidate)) return candidate;
    }
  };
  const fill = tint(away, c => contrast(inverse, c) >= 4.5);
  if (!fill) return '';
  const hover = mix(fill, away, 0.12);
  const page = color('g');
  const soft = mix(page, paint, 0.1);
  // 'sel' also follows acc-pale, including in list rows with secondary text.
  const pale = ['tx', 'm1', 'm2'].every(k => contrast(color(k), soft) >= 4.5) ? soft : page;
  const surfaces = ['g', 'ground-list', 'ground-detail', 'pop', 'raise', 's1'].map(color).concat([pale]);
  const link = tint(color('tx'), c => surfaces.every(bg => contrast(c, bg) >= 4.5));
  if (!link || contrast(inverse, hover) < 4.5) return '';
  const tokens = {
    acc: hex(fill) === value.toLowerCase() ? value : hex(fill),
    'acc-on': hex(inverse), 'acc-hov': hex(hover), 'acc-tx': hex(link),
    'acc-pale': hex(pale), 'acc-ring': hex(mix(page, link, 0.24)),
  };
  return Object.entries(tokens).map(([k,v]) => '--color-' + k + ':' + v).join(';');
}
