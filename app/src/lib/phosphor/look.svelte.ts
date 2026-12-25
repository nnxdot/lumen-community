// What Phosphor's pieces read of the look (round 16, lane phosphor). Lane theme's engine puts a theme on the page as
// attributes on <html> (data-look-icons, data-look-material, data-look-motion, data-look-rules, data-look-title-case,
// data-look-density, data-mode) and custom properties; nothing here imports it. One observer follows those attributes
// (nothing runs at rest) and:
// - with data-look-icons="pixel", loads the pixel icons (phosphor/pixel-icons.ts, about 5 KB, never in the first
//   script) once, and Icon.svelte draws every icon from them; back to "solar" at once, with no reload;
// - with data-look-material="oil", loads the oil's drawer (phosphor/oil.ts), which draws the oil's pictures once for the
//   theme's inks and draws them again only when the inks change.
// phosphor.css does the rest from the attributes alone.
import { WP } from '../words-phosphor';

export const phos = $state<{ pixel: boolean; paths: Record<string, string> | null; glyph: Record<string, string> | null; marks: typeof import('./agent-marks') | null }>({ pixel: false, paths: null, glyph: null, marks: null });

let loading = false;
let oil: Promise<{ start(): void; stop(): void }> | null = null;
let oilOn = false;

function read() {
  const root = document.documentElement;
  const pixel = root.getAttribute('data-look-icons') === 'pixel';
  phos.pixel = pixel;
  if (pixel && !phos.paths && !loading) {
    loading = true;
    void Promise.all([import('./pixel-icons'), import('./agent-marks')]).then(([m, a]) => {
      phos.paths = m.PATHS;
      phos.glyph = m.GLYPH;
      // Round 17: the agents' mascots with them.
      phos.marks = a;
      root.setAttribute('data-phos-px', 'ready');
    });
  }
  const wantOil = root.getAttribute('data-look-material') === 'oil';
  if (wantOil !== oilOn) {
    oilOn = wantOil;
    oil ??= import('./oil').then((m) => m.drawer);
    void oil.then((d) => (oilOn ? d.start() : d.stop()));
  }
}

if (typeof document !== 'undefined' && typeof MutationObserver !== 'undefined') {
  // The speaker tag's word for phosphor.css (a stylesheet of its own, so nothing else that writes the root's style
  // takes it away).
  const words = document.createElement('style');
  words.id = 'phos-words';
  words.textContent = `:root{--phos-you:${JSON.stringify(WP.you)}}`;
  document.head.appendChild(words);
  read();
  new MutationObserver(read).observe(document.documentElement, { attributes: true, attributeFilter: ['data-look-icons', 'data-look-material'] });
}

/** A glyph's path for an icon name under the pixel icons, or null (not pixel, not loaded yet, or a name without one). */
export function pixelPath(name: string): string | null {
  if (!phos.pixel || !phos.paths || !phos.glyph) return null;
  const g = phos.glyph[name];
  return g ? (phos.paths[g] ?? null) : null;
}

/** The size a pixel icon asked for at `size` is drawn at, as old Lumen's IconSize.snap: whole multiples of its 9
 *  squares (a tie goes up), never under 9; and where that box sits in the icon's own box, on whole pixels. */
export function pixelBox(size: number): { cell: number; view: string } {
  const cell = Math.max(1, Math.floor(size / 9 + 0.5));
  const off = Math.floor((size - cell * 9) / 2);
  const u = size / cell;
  return { cell, view: `${-off / cell} ${-off / cell} ${u} ${u}` };
}

/** Phosphor's one entrance: under data-look-motion="dissolve" a sheet, menu or screen dissolves in through the Bayer
 *  pattern (phosphor.css `.phos-dis`, about 200 ms) and nothing else moves; under reduced motion nothing at all. True
 *  when it took the entrance, so the caller's own (a sheet's rise) is skipped. */
export function dissolveIn(node: Element): boolean {
  if (typeof document === 'undefined' || document.documentElement.getAttribute('data-look-motion') !== 'dissolve') return false;
  if (typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches) return true;
  node.classList.add('phos-dis');
  node.addEventListener('animationend', () => node.classList.remove('phos-dis'), { once: true });
  return true;
}
