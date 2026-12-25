import { interactiveKinds, readInteractive, type Interactive } from './interactive';
import { fileVisualKind } from './visual-file';

// A chart an agent writes into its reply (THREAD-01; the current Lumen's Visuals.kt, with the same inputs): a fenced
// `lumen-visual` (or `lumen-chart`, `visual`) block of JSON with a `type` of bar, line, area, pie, metrics, table,
// checklist, timeline, progress, map, image, graph, model, scatter3d, html or an interactive kind. Read here into plain
// numbers and words, and drawn by Visual.svelte as elements. One that cannot be drawn says why in its place.

export type Point = {
  id: number;
  label: string;
  value: number;
  series?: string;
  detail?: string;
  file?: string;
  threadId?: string;
  done?: boolean;
  delta?: string;
  previous?: number;
  better?: 'lower'|'higher';
  display?: string;
  x?: number;
  y?: number;
  z?: number;
  lat?: number;
  lon?: number;
};
export type Spec = {
  kind: string;
  interactive?: Interactive;
  title?: string;
  caption?: string;
  unit?: string;
  points: Point[];
  columns: string[];
  rows: string[][];
  path?: string;
  nodes: { id: string; label: string }[];
  edges: { from: string; to: string; label?: string }[];
  direction: 'TD' | 'LR';
  html?: string;
  height?: number;
  /** Round 15: bars stacked rather than grouped. */
  stacked?: boolean;
  /** Round 15: how many items the block had, before the limit (VISUAL_LIMITS.points). */
  total: number;
};

export const VISUAL_LIMITS = { chars: 400000, points: 2000, rows: 2000, columns: 40 };
export const KINDS = new Set(['bar', 'line', 'area', 'pie', 'metrics', 'table', 'checklist', 'timeline', 'progress', 'model', 'scatter3d', 'map', 'image', 'graph', 'html', ...interactiveKinds]);

type J = unknown;
const obj = (v: J): Record<string, J> | undefined => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, J>) : undefined);
const arr = (v: J): J[] | undefined => (Array.isArray(v) ? v : undefined);
const str = (v: J): string | undefined => (typeof v === 'string' ? v.slice(0, 2000) : undefined);
const numOf = (v: J): number | undefined => (typeof v === 'number' && Number.isFinite(v) ? v : undefined);
const cell = (v: J): string => (typeof v === 'string' ? v.slice(0, 2000) : typeof v === 'number' ? fmt(v) : typeof v === 'boolean' ? (v ? '✓' : '—') : '');

// A chart can only ask to open a relative file through the existing Files panel.
// Reject protocols, absolute paths, control characters and navigation segments.
export function chartFile(value: unknown) {
  if (typeof value !== 'string' || !value || value.length > 1024 || /[\\:\x00-\x1f\x7f]/.test(value)) return;
  if (value.split('/').some(s => !s || s === '..' || s === '.')) return;
  return value;
}

/** Null while the JSON is still being written, or when it is not a chart. */
export function readVisual(source: string): Spec | null {
  if (source.length > VISUAL_LIMITS.chars) return null;
  let j: J;
  try {
    j = JSON.parse(source.trim());
  } catch {
    return null;
  }
  const o = obj(j);
  const rawKind = str(o?.type)?.toLowerCase().replaceAll('_','-') ?? (o && fileVisualKind(o));
  const kind = rawKind === 'generative-controls' ? 'controls' : rawKind;
  if (!o || !kind || !KINDS.has(kind)) return null;
  // What it draws is in `data` (or `items`); a diagram's nodes and edges, a table's columns and rows, may be inside a
  // `data` object instead of beside `type`: read there as well.
  const inner = obj(o.data);
  const part = (k: string) => arr(o[k]) ?? arr(inner?.[k]);
  // Round 17 (Sam's picture 29): one value beside `type` (`{"type": "progress", "value": 0.9}`) is one item.
  const one = numOf(o.value) !== undefined || str(o.value) ? [{ ...o, label: str(o.label) ?? '', value: o.value, delta: o.delta }] : [];
  const all = arr(o.data) ?? arr(o.items) ?? one;
  if (interactiveKinds.includes(kind)) {
    const interactive = readInteractive(kind, o, all, chartFile);
    if (!interactive) return null;
    return { kind, interactive, title: str(o.title), caption: str(o.caption), unit: str(o.unit),
      points: [], columns: [], rows: [], nodes: [], edges: [], direction: 'TD', total: 0 };
  }
  const items = all.slice(0, VISUAL_LIMITS.points);
  const points: Point[] = items.map((it, id) => {
    const x = obj(it) ?? {};
    const raw = x.value;
    const shown = str(raw);
    const delta = str(x.delta) ?? (numOf(x.delta) !== undefined ? (numOf(x.delta)! >= 0 ? '+' : '') + fmt(numOf(x.delta)!) : undefined);
    return {
      id,
      ...(chartFile(x.file) ? { file: chartFile(x.file) } : {}),
      ...(typeof x.threadId === 'string' && /^[\w-]{1,128}$/.test(x.threadId) ? { threadId: x.threadId } : {}),
      label: str(x.label) ?? str(x.title) ?? str(x.text) ?? str(x.name) ?? (typeof it === 'string' ? it.slice(0, 2000) : ''),
      value: numOf(raw) ?? (shown ? Number(shown.replace(/[^0-9.\-]/g, '')) || 0 : 0),
      ...(str(x.series) ? { series: str(x.series) } : {}),
      ...((str(x.detail) ?? str(x.date)) ? { detail: str(x.detail) ?? str(x.date) } : {}),
      ...(typeof x.done === 'boolean' ? { done: x.done } : {}),
      ...(numOf(raw)!==undefined && numOf(x.previous)!==undefined?{previous:numOf(x.previous)}:{}),
      ...(x.better==='lower'||x.better==='higher'?{better:x.better as 'lower'|'higher'}:{}),
      ...(delta ? { delta } : {}),
      ...(shown ? { display: shown } : {}),
      ...(numOf(x.x) !== undefined ? { x: numOf(x.x) } : {}),
      ...(numOf(x.y) !== undefined ? { y: numOf(x.y) } : {}),
      ...(numOf(x.z) !== undefined ? { z: numOf(x.z) } : {}),
      ...((numOf(x.lat) ?? numOf(x.latitude)) !== undefined ? { lat: numOf(x.lat) ?? numOf(x.latitude) } : {}),
      ...((numOf(x.lon) ?? numOf(x.lng) ?? numOf(x.longitude)) !== undefined ? { lon: numOf(x.lon) ?? numOf(x.lng) ?? numOf(x.longitude) } : {}),
    };
  });
  const dir = str(o.direction) ?? str(inner?.direction);
  return {
    kind,
    title: str(o.title),
    caption: str(o.caption) ?? str(o.subtitle),
    unit: str(o.unit),
    points,
    columns: (part('columns') ?? []).slice(0, VISUAL_LIMITS.columns).map(cell),
    rows: (part('rows') ?? []).slice(0, VISUAL_LIMITS.rows).map((r) => (arr(r) ?? []).slice(0, VISUAL_LIMITS.columns).map(cell)),
    path: str(o.path) ?? str(o.url) ?? str(o.file),
    nodes: (part('nodes') ?? []).flatMap((n) => {
      if (typeof n === 'string') return [{ id: n, label: n }];
      const id = str(obj(n)?.id);
      return id ? [{ id, label: str(obj(n)?.label) ?? id }] : [];
    }),
    edges: (part('edges') ?? []).flatMap((e) => {
      const x = obj(e);
      const from = str(x?.from) ?? str(x?.source),
        to = str(x?.to) ?? str(x?.target);
      return from && to ? [{ from, to, ...(str(x?.label) ? { label: str(x?.label) } : {}) }] : [];
    }),
    direction: dir?.toUpperCase() === 'LR' ? 'LR' : 'TD',
    html: typeof o.html === 'string' ? o.html.slice(0, 200000) : undefined,
    height: numOf(o.height),
    ...(o.stacked === true ? { stacked: true } : {}),
    total: all.length,
  };
}

/** Round 15, lane visuals: a series' colour. One series is the accent; two are the accent's two tones (Solar's
 * duotone, `--vc-before` in visual-card.css); more keep the series colours in their order. */
export function colourOf(k: number, n: number): string {
  if (n === 1) return 'var(--color-acc)';
  if (n === 2) return k === 0 ? 'var(--vc-before)' : 'var(--color-acc)';
  return `var(--color-ser${Math.min(k, 7) + 1})`;
}

/** Round 15: the data of a chart as rows, for its Table view and for Copy: the label, then each series' value. */
export function rowsOf(s: Spec): { head: string[]; rows: string[][] } {
  if (s.kind === 'table') return { head: s.columns, rows: s.rows };
  const series = [...new Set(s.points.map((p) => p.series ?? ''))];
  const labels = [...new Set(s.points.map((p) => p.label))];
  const show = (p?: Point) => (p ? (p.display ?? fmt(p.value)) : '');
  if (series.length <= 1) {
    const unit = s.unit ? [s.unit] : [s.kind === 'checklist' ? 'Done' : 'Value'];
    return { head: ['', ...unit], rows: s.points.map((p) => [p.label, s.kind === 'checklist' ? (p.done ? '✓' : '') : show(p)]) };
  }
  const byLabel=new Map<string,Map<string,Point>>();
  for(const p of s.points){
    if(!byLabel.has(p.label))byLabel.set(p.label,new Map());
    const row=byLabel.get(p.label)!;
    if(!row.has(p.series??''))row.set(p.series??'',p);
  }
  return { head: ['', ...series], rows: labels.map(l=>[l,...series.map(n=>show(byLabel.get(l)?.get(n)))]) };
}

/** The rows as tab-separated text, for the clipboard (a spreadsheet takes it as cells). */
export const tsv = (t: { head: string[]; rows: string[][] }) => [t.head, ...t.rows].map((r) => r.map((c) => c.replace(/[\t\n]/g, ' ')).join('\t')).join('\n');

/** Why this chart cannot be drawn, or null when it can. */
export function problem(s: Spec): 'nothing' | 'places' | null {
  if (s.interactive) return null;
  switch (s.kind) {
    case 'table':
      return s.rows.length || s.columns.length ? null : 'nothing';
    case 'map':
      return s.points.some((p) => p.lat !== undefined && p.lon !== undefined) ? null : 'places';
    case 'graph':
      return s.nodes.length || s.edges.length ? null : 'nothing';
    case 'model':
    case 'image':
    case 'html':
      return null;
    case 'scatter3d':
      return s.points.some((p) => p.x !== undefined && p.y !== undefined) ? null : 'nothing';
    default:
      return s.points.length ? null : 'nothing';
  }
}

/** A number as a person reads it: whole where it is whole, at most `places` after the point, with thousands marked. */
export function fmt(n: number, places = 2): string {
  if (!Number.isFinite(n)) return '';
  const r = Math.round(n * 10 ** places) / 10 ** places;
  return r.toLocaleString('en', { maximumFractionDigits: places });
}

/** Round numbers for an axis from `low` to `high`. */
export function ticks(low: number, high: number, count = 4): number[] {
  const span = high - low > 0 ? high - low : 1;
  const rough = span / count;
  const mag = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 2.5, 5, 10].find((k) => k * mag >= rough)! * mag;
  const start = Math.floor(low / step) * step;
  const end = Math.ceil(high / step) * step;
  const out: number[] = [];
  for (let v = start; v <= end + step / 2 && out.length < 20; v += step) out.push(Math.round(v / step) * step);
  return out;
}
