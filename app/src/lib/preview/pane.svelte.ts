// Which threads show their Preview pane, how wide, and at what size, remembered on this device (PREVIEW.md). Loaded
// with the thread's screen or the first time a preview is opened; open.svelte.ts is what the first script has.

const KEY = 'lumen-next.preview';
/** Threads remembered at most; the oldest is forgotten first. */
const KEEP = 200;

export type PreviewSize = 'fit' | 'phone' | 'tablet' | 'fold' | 'desktop';
interface Kept {
  open: Record<string, 1>;
  w: Record<string, number>;
  size: PreviewSize;
  /** PANELS-32: reload the page when the project's files change (on unless turned off, as in the current Lumen). */
  auto: boolean;
}
function load(): Kept {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) || 'null');
    if (v && typeof v === 'object') {
      return {
        open: v.open && typeof v.open === 'object' ? v.open : {},
        w: v.w && typeof v.w === 'object' ? v.w : {},
        size: v.size === 'phone' || v.size === 'tablet' || v.size === 'fold' || v.size === 'desktop' ? v.size : 'fit',
        auto: v.auto !== false,
      };
    }
  } catch {
    /* none kept, or no storage */
  }
  return { open: {}, w: {}, size: 'fit', auto: true };
}

export const pv = $state(load());

function trim(r: Record<string, unknown>) {
  const ks = Object.keys(r);
  for (let i = 0; i < ks.length - KEEP; i++) delete r[ks[i]];
}
function save() {
  trim(pv.open);
  trim(pv.w);
  try {
    localStorage.setItem(KEY, JSON.stringify({ open: pv.open, w: pv.w, size: pv.size, auto: pv.auto }));
  } catch {
    /* no storage: kept for this session only */
  }
}

export function previewShown(id: string) {
  return !!pv.open[id];
}
export function showPreview(id: string, on: boolean) {
  if (on) {
    delete pv.open[id];
    pv.open[id] = 1;
  } else delete pv.open[id];
  save();
}
export function previewWidth(id: string): number | undefined {
  return pv.w[id];
}
export function setPreviewWidth(id: string, px: number) {
  delete pv.w[id];
  pv.w[id] = Math.round(px);
  save();
}
export function setPreviewSize(s: PreviewSize) {
  pv.size = s;
  save();
}
export function setAutoReload(on: boolean) {
  pv.auto = on;
  save();
}
