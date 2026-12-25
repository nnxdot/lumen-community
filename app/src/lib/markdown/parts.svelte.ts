import { fileVisualKind } from './visual-file';

// Round 18, lane open (docs/reports/R18-OPEN.md): the renderers a reply's visuals need, each loaded once and then
// handed out at once. Before, every visual was drawn under `{#await import(…)}`, whose waiting branch was the block's
// source: each time a thread was opened (seen before or not) its cards, diagrams and formulas showed as JSON, Mermaid
// and TeX for a few frames, then turned into their drawings and the reply grew under her. Now a block whose parts
// aren't here yet holds a quiet placeholder of the size it last had (kept per block, here and across a restart), its
// parts are asked for by ready() when the block is mounted, and once loaded they draw in the same frame as the reply.
// Nothing here is in the first script: it loads with the Markdown renderer, or when a thread is pressed.
import type { Component } from 'svelte';

class Part {
  c = $state.raw<Component<any> | null>(null);
  private p: Promise<void> | null = null;
  constructor(private load: () => Promise<{ default: Component<any> }>) {}
  get(): Promise<void> {
    return (this.p ??= this.load().then(
      (m) => void (this.c = m.default),
      () => void (this.p = null),
    ));
  }
  /** The component if it is here; else asks for it (once) and gives null. */
  want(): Component<any> | null {
    if (!this.c) void this.get();
    return this.c;
  }
}

export const parts = {
  rich: new Part(() => Promise.all([import('./Rich.svelte'), import('../media/view.svelte').then((m) => m.sheet())]).then(([m]) => m)),
  math: new Part(() => import('./Math.svelte')),
  diagram: new Part(() => import('./Diagram.svelte')),
  visual: new Part(() => import('./Visual.svelte')),
  gallery: new Part(() => import('./Gallery.svelte')),
  model: new Part(() => import('./Model.svelte')),
  card: new Part(() => import('./HtmlCard.svelte')),
  seq: new Part(() => import('./DiagramSeq.svelte')),
  gantt: new Part(() => import('./DiagramGantt.svelte')),
};
export type PartName = keyof typeof parts;

const VISUAL = new Set(['lumen-visual', 'lumen-chart', 'visual']);
/** What a block needs drawn: its language (a fence's, or 'math' / 'pics') and its source. */
export function needs(lang: string, v: string, many = false): PartName[] {
  const l = lang.toLowerCase();
  if (l === 'math') return ['rich', 'math'];
  if (l === 'pics') return many ? ['rich', 'gallery'] : ['rich'];
  if (l === 'mermaid') {
    const k = /^\s*(?:%%[^\n]*\n\s*)*(\w+)/.exec(v)?.[1] ?? '';
    return ['rich', 'diagram', ...(k === 'sequenceDiagram' ? (['seq'] as const) : k === 'gantt' ? (['gantt'] as const) : /^(pie|timeline|xychart|quadrant)/.test(k) ? (['visual'] as const) : [])];
  }
  if (VISUAL.has(l)) {
    const t = typeOf(v);
    return ['rich', 'visual', ...(t === 'model' || t === 'scatter3d' ? (['model'] as const) : t === 'html' ? (['card'] as const) : [])];
  }
  return ['rich'];
}
function typeOf(v: string): string {
  const explicit = /"type"\s*:\s*"([\w-]+)"/.exec(v)?.[1];
  if (explicit) return explicit;
  // Preload the inferred renderer too, so the placeholder stays until it is ready.
  if (v.length <= 400000 && v.includes('"path"') && v.trimEnd().endsWith('}')) {
    try { return fileVisualKind(JSON.parse(v)) ?? ''; } catch { /* still arriving */ }
  }
  return '';
}
/** Whether every part is here (reading each, so a caller is drawn again when the last one comes). */
export function ready(ns: readonly PartName[]): boolean {
  let all = true;
  for (const n of ns) if (!parts[n].want()) all = false;
  return all;
}

// ---------- the size each block last had ----------
const KEY = 'lumen.visH';
const MAX = 400;
/** Each block's height and its top and bottom margins, as drawn. */
export type Size = [h: number, top: number, bottom: number];
let sizes: Map<string, Size> | null = null;
let saveT: ReturnType<typeof setTimeout> | undefined;
function known(): Map<string, Size> {
  if (sizes) return sizes;
  sizes = new Map();
  try {
    const o = JSON.parse(localStorage.getItem(KEY) ?? '[]') as [string, Size][];
    if (Array.isArray(o)) for (const [k, z] of o) if (typeof k === 'string' && Array.isArray(z) && z.length === 3 && z.every((n) => typeof n === 'number' && n >= 0 && n < 5000)) sizes.set(k, z);
  } catch {
    // Storage can be missing or refused: sizes are then kept for this run only.
  }
  return sizes;
}
function save() {
  clearTimeout(saveT);
  saveT = setTimeout(() => {
    try {
      localStorage.setItem(KEY, JSON.stringify([...known()].slice(-MAX)));
    } catch {
      // As above.
    }
  }, 1500);
}
/** A short key for a block: its kind and source (and the layout, since a card's height follows its width). */
export function blockKey(layout: string, lang: string, v: string): string {
  let h = 0x811c9dc5;
  for (let i = 0; i < v.length; i++) h = Math.imul(h ^ v.charCodeAt(i), 0x01000193);
  return `${layout[0]}:${lang}:${v.length}:${(h >>> 0).toString(36)}`;
}
/** A sensible height for a block of this kind not seen before (its card as drawn at the column's width). */
export function guess(lang: string, v: string, layout: string): number {
  const l = lang.toLowerCase();
  const phone = layout === 'phone';
  if (l === 'math') return 56;
  if (l === 'pics') return phone ? 240 : 300;
  if (l === 'mermaid') {
    const k = /^\s*(\w+)/.exec(v)?.[1] ?? '';
    return k === 'gantt' ? 250 : k === 'sequenceDiagram' ? 330 : 380;
  }
  const t = typeOf(v);
  const H: Record<string, number> = { line: 330, area: 330, bar: 330, pie: 250, metrics: phone ? 250 : 170, progress: 140, table: 250, timeline: 300, checklist: 220, map: phone ? 520 : 470, scatter3d: 390, model: 420, image: 340, html: 330, graph: 380 };
  const interactive: Record<string, number> = {
    controls: phone ? 480 : 400, calculator: 315, 'before-after': phone ? 345 : 490,
    'build-lanes': 415, 'cost-flow': 430, 'file-map': phone ? 510 : 610,
  };
  return H[t] ?? interactive[t.replaceAll('_','-')] ?? 300;
}
export const sizeOf = (key: string) => known().get(key);

// One observer for every visual on screen: when a block's drawing (not its placeholder) changes height, its size is
// kept. It fires only when a size changes, so nothing runs while nothing does.
let ro: ResizeObserver | null = null;
const keyOf = new WeakMap<Element, string>();
function observer() {
  return (ro ??= new ResizeObserver((es) => {
    let changed = false;
    for (const e of es) {
      const k = keyOf.get(e.target);
      const el = e.target as HTMLElement;
      if (!k || el.classList.contains('vis-wait') || !el.isConnected || held.has(el)) continue;
      const cs = getComputedStyle(el);
      const r1 = (n: number) => Math.round(n * 10) / 10;
      const z: Size = [r1(el.getBoundingClientRect().height), r1(parseFloat(cs.marginTop) || 0), r1(parseFloat(cs.marginBottom) || 0)];
      const was = known().get(k);
      if (z[0] > 0 && (!was || was[0] !== z[0] || was[1] !== z[1] || was[2] !== z[2])) {
        known().delete(k);
        known().set(k, z);
        changed = true;
      }
    }
    if (changed) save();
  }));
}
/** Round 18 (steady): inline math's drawn width, kept as a block's size is (`[width, 0, 0]`, its key's kind `imath`).
 *  It waits as an empty run of that width; waiting as its TeX, which is wider than the formula, it wrapped its line on
 *  a phone and the line closed up by a line's height when the formula came (the 22 px a phone moved by after a
 *  restart). Read once, a frame after it is drawn: nothing runs after. */
export const keepWidth = (key: string) => (node: HTMLElement) => {
  const f = requestAnimationFrame(() => {
    const m = node.querySelector('.mth');
    const w = m ? Math.round(m.getBoundingClientRect().width * 10) / 10 : 0;
    if (w > 0 && w < 5000 && known().get(key)?.[0] !== w) {
      known().delete(key);
      known().set(key, [w, 0, 0]);
      save();
    }
  });
  return () => cancelAnimationFrame(f);
};
/** Drawings held at their last size while what they show loads (a model's file, a picture). */
const held = new WeakSet<Element>();
/** How long a drawing is held at its last size at most: what it loads comes well within it on a computer or a phone. */
const HOLD_MS = 1200;
/** An attachment on a block's wrapper (display: contents): keeps the size of whatever it holds once drawn, and holds
 *  a drawing drawn again at its last size for a moment, so a card whose own content loads late (a 3D model, a
 *  picture, an HTML card) doesn't grow under her when a thread opens. */
export const keep = (key: string) => (node: HTMLElement) => {
  // A block still being written has no key: its size isn't kept until it is whole.
  if (!key) return;
  let cur: HTMLElement | null = null;
  let hold: ReturnType<typeof setTimeout> | undefined;
  const free = (el: HTMLElement) => {
    if (!held.delete(el)) return;
    el.style.minHeight = '';
    observer().unobserve(el);
    observer().observe(el);
  };
  const aim = () => {
    // The drawing itself: its card's hidden mark (VisualCard's) is passed over.
    const c = ([...node.children].find((e) => !(e as HTMLElement).hidden) as HTMLElement | undefined) ?? null;
    if (c === cur) return;
    if (cur) (observer().unobserve(cur), free(cur), clearTimeout(hold));
    cur = c;
    if (!c) return;
    keyOf.set(c, key);
    const z = c.classList.contains('vis-wait') ? undefined : known().get(key);
    if (z && !c.style.minHeight) {
      held.add(c);
      c.style.minHeight = `${z[0]}px`;
      hold = setTimeout(() => free(c), HOLD_MS);
    }
    observer().observe(c);
  };
  const mo = new MutationObserver(aim);
  mo.observe(node, { childList: true });
  aim();
  return () => {
    mo.disconnect();
    clearTimeout(hold);
    if (cur) (observer().unobserve(cur), free(cur));
  };
};
