// Phosphor's oil as pictures (round 16, lane phosphor): old Lumen's seven inks (the ground, deep water, its three film
// colours, the accent and the ink; phosphor.css --oil-0 to --oil-6, which follow the theme's tokens) ordered-dithered
// through the Bayer 4x4 pattern into square pixels, as old Lumen's OilPatch drew them. Loaded only under
// data-look-material="oil" (phosphor/look.svelte.ts). Two pictures, each drawn once for the inks in use and put on the
// page as custom properties in a stylesheet of its own: the strip under a working row (--phos-oil-strip) and the drop on
// an empty page (--phos-oil-drop). They are drawn again only when the inks change (another mode, another theme): never
// on a frame, never at rest. The strip moves only while its row works, by phosphor.css (a transform, none under reduced
// motion).

/** Bayer's 4x4 thresholds, 0 to 15. */
export const BAYER4 = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/** The film's thickness at a square, 0 to 1: a few slow waves, so each square's ink is what old Lumen's swirl gave
 *  near it (a drawing, not its shader: the shader's fbm is far more than a strip of a few pixels needs). */
function field(x: number, y: number, seed: number, scale = 22): number {
  const u = x / scale, v = y / scale;
  const f = 0.5 + 0.24 * Math.sin(u * 1.7 + seed) + 0.17 * Math.sin(v * 2.3 + u * 0.8 + seed * 2) + 0.12 * Math.sin((u + v) * 3.1 + seed * 3) + 0.07 * Math.sin(u * 5.3 - v * 1.1 + seed * 5);
  return Math.max(0, Math.min(0.999, f));
}

/** The ink a square takes: its thickness between two neighbouring inks, the Bayer threshold deciding which. */
export function inkAt(x: number, y: number, seed: number, n: number, scale = 22): number {
  const t = field(x, y, seed, scale) * (n - 1);
  const k = Math.floor(t);
  return (t - k) * 16 > BAYER4[(y % 4) * 4 + (x % 4)] + 0.5 ? Math.min(n - 1, k + 1) : k;
}

/** A picture `w` by `h` squares, each square `inks[...]`; `keep(x, y)` false leaves a square clear. */
function draw(w: number, h: number, inks: string[], seed: number, scale: number, keep: (x: number, y: number) => boolean = () => true): string {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const g = c.getContext('2d');
  if (!g) return 'none';
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      if (!keep(x, y)) continue;
      g.fillStyle = inks[inkAt(x, y, seed, inks.length, scale)];
      g.fillRect(x, y, 1, 1);
    }
  return `url("${c.toDataURL('image/png')}")`;
}

/** The seven inks as the page has them now (phosphor.css --oil-0 to --oil-6). */
function inks(): string[] {
  const probe = document.createElement('i');
  probe.style.display = 'none';
  document.body.appendChild(probe);
  const out: string[] = [];
  for (let i = 0; i < 7; i++) {
    probe.style.color = `var(--oil-${i})`;
    out.push(getComputedStyle(probe).color);
  }
  probe.remove();
  return out;
}

let sheet: HTMLStyleElement | null = null;
let last = '';
let watch: MutationObserver | null = null;
let queued = 0;

function paint() {
  queued = 0;
  const k = inks();
  const key = k.join('|');
  if (key === last && sheet?.isConnected) return;
  last = key;
  // The strip: 512 squares by 2 (1,024 by 4 px at 2 px a square), twice the widest row so its drift never shows an
  // edge; the drop: 13 squares round (52 px at 4 px a square), the page's own icon drawn over it by the page.
  const strip = draw(512, 2, k, 1.3, 22);
  const r = 6.5;
  const drop = draw(13, 13, k, 4.1, 5, (x, y) => (x + 0.5 - r) ** 2 + (y + 0.5 - r) ** 2 <= r * r);
  sheet ??= document.createElement('style');
  sheet.id = 'phos-oil';
  sheet.textContent = `:root{--phos-oil-strip:${strip};--phos-oil-drop:${drop}}`;
  if (!sheet.isConnected) document.head.appendChild(sheet);
}

const later = () => {
  if (!queued) queued = requestAnimationFrame(paint);
};

export const drawer = {
  start() {
    paint();
    // The inks follow the theme: another mode or theme changes the root's attributes or its styles (a token set on the
    // root, a stylesheet put in the head). Looked at once on the next frame after such a change; nothing at rest.
    watch ??= new MutationObserver((ms) => {
      const ours = (m: MutationRecord) => m.target === sheet || (m.target as Node).parentNode === sheet || (m.type === 'childList' && [...m.addedNodes, ...m.removedNodes].every((n) => n === sheet));
      if (ms.every(ours)) return;
      later();
    });
    watch.observe(document.documentElement, { attributes: true });
    watch.observe(document.head, { childList: true, subtree: true, characterData: true });
  },
  stop() {
    watch?.disconnect();
    if (queued) cancelAnimationFrame(queued);
    queued = 0;
    sheet?.remove();
    last = '';
  },
};
