// Round 18 (lane marks): the rules a theme's agent marks are held to, the same as the engine's (lumen-proto marks.rs
// check_marks), with every problem listed at once.
import AGENTS from './agents.json';
import type { ThemeMarks } from './types';
import { BASE, effective } from '../theme/base';
import { contrast, over, parseColour, type Rgba } from '../theme/colour';

export const MARK_AGENTS: { need: string[]; may: string[]; alias: Record<string, string> } = AGENTS;
export const MARK_CONTRAST = 3;
const PATH_CHARS = 2000;
const hex = (v: unknown) => typeof v === 'string' && /^#[0-9a-fA-F]{6}$/.test(v);
const pathOk = (d: string) => {
  const t = d.trimStart();
  return t.length > 0 && t.length <= PATH_CHARS && /^[Mm]/.test(t) && /^[MmLlHhVvCcSsQqTtAaZz0-9., -]*$/.test(t);
};
const floor2 = (r: number) => (Math.floor(r * 100) / 100).toFixed(2);

/** Every reason a theme's marks can't be used; empty when they can (or it has none). */
export function marksProblems(t: { marks?: ThemeMarks | null; modes?: { light?: Record<string, string>; dark?: Record<string, string> } }): string[] {
  const m = t.marks;
  if (m === undefined || m === null) return [];
  const out: string[] = [];
  if (m.kind !== 'pixel' && m.kind !== 'path') return ['marks.kind must be pixel (square pixel grids) or path (SVG paths on one grid).'];
  const pixel = m.kind === 'pixel';
  const [lo, hi] = pixel ? [5, 16] : [8, 48];
  const gridOk = Number.isInteger(m.grid) && m.grid >= lo && m.grid <= hi;
  if (!gridOk) out.push(`marks.grid must be ${lo} to ${hi} for a ${m.kind} set, not ${m.grid}.`);
  const stroke = m.stroke ?? 0;
  if (pixel && stroke !== 0) out.push('marks.stroke is for path sets only; a pixel set leaves it out.');
  if (!pixel && !(typeof stroke === 'number' && Number.isFinite(stroke) && stroke >= 0 && stroke <= m.grid / 4)) out.push(`marks.stroke must be from 0 (filled) to ${m.grid / 4} (a quarter of the grid).`);
  const agents = m.agents && typeof m.agents === 'object' ? m.agents : {};
  const missing = MARK_AGENTS.need.filter((k) => !(k in agents));
  if (missing.length) out.push(`marks.agents misses ${missing.length} of the agents Lumen knows: ${missing.join(', ')}. A set gives a mark for every one (bot is Lumi's and every bot's face).`);
  const keys = Object.keys(agents).sort();
  const unknown = keys.filter((k) => !MARK_AGENTS.need.includes(k) && !MARK_AGENTS.may.includes(k));
  if (unknown.length) out.push(`marks.agents names agents Lumen does not know: ${unknown.join(', ')}. The keys are ${MARK_AGENTS.need.join(', ')} (and, if you like, ${MARK_AGENTS.may.join(', ')}).`);
  for (const k of keys) {
    const mk = agents[k] ?? {};
    const at = `marks.agents.${k}`;
    const rows = Array.isArray(mk.rows) ? mk.rows : [];
    const d = typeof mk.d === 'string' ? mk.d : '';
    if (pixel) {
      if (d) out.push(`${at} gives a path in a pixel set; every mark in a set is drawn the same way (rows here).`);
      else if (gridOk) {
        const n = m.grid;
        if (!(rows.length === n && rows.every((r) => typeof r === 'string' && r.length === n && /^[#.]+$/.test(r)))) out.push(`${at}.rows must be ${n} rows of ${n} characters, each # (drawn) or . (empty), as the grid is ${n}.`);
        else if (!rows.some((r) => r.includes('#'))) out.push(`${at}.rows draw nothing.`);
      }
    } else if (rows.length) out.push(`${at} gives rows in a path set; every mark in a set is drawn the same way (d here).`);
    else if (!pathOk(d)) out.push(`${at}.d must be an SVG path on the 0 0 ${m.grid} ${m.grid} grid: commands and numbers only (no e notation), starting with M, at most ${PATH_CHARS} characters.`);
    if (k === 'bot') {
      if (mk.ink) out.push('marks.agents.bot takes no ink: each bot draws its face in its own colour.');
      continue;
    }
    if (!mk.ink) {
      out.push(`${at} needs ink {light, dark}: its colour in each mode, as #rrggbb.`);
      continue;
    }
    for (const mode of ['light', 'dark'] as const) {
      const v = mk.ink[mode];
      if (!hex(v)) {
        out.push(`${at}.ink.${mode} "${v}" must be a colour as #rrggbb.`);
        continue;
      }
      const f = parseColour(v)!;
      const own = t.modes?.[mode] ?? {};
      const base = BASE.modes[mode];
      const pg = effective(own, base, 'g');
      const page: Rgba = pg ? over(pg, [255, 255, 255, 1]) : [255, 255, 255, 1];
      for (const ground of ['g', 's1']) {
        let g = effective(own, base, ground);
        if (!g) continue;
        if (g[3] < 1) g = over(g, page);
        const r = contrast(f, g);
        if (r < MARK_CONTRAST) {
          out.push(`In ${mode}, ${at}.ink.${mode} "${v}" is ${floor2(r)}:1 on ${ground}; a mark needs ${MARK_CONTRAST}:1 or more.`);
          break;
        }
      }
    }
  }
  return out;
}
