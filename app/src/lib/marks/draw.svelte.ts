// Round 18 (lane marks): the agent marks drawn now. A theme that gives its own set (marks.rs, checked by the engine
// and again by the theme check here) supplies agent marks. Bot faces always use Blots or a custom picture.
import AGENTS from './agents.json';
import type { ThemeMark, ThemeMarks } from './types';
import { phos } from '../phosphor/look.svelte';

/** The set the theme on the page gives, or null. */
export const marks = $state<{ theme: ThemeMarks | null }>({ theme: null });

const HEX = /^#[0-9a-fA-F]{6}$/;
const PATH = /^\s*[Mm][MmLlHhVvCcSsQqTtAaZz0-9., -]*$/;
const KNOWN = new Set([...AGENTS.need, ...AGENTS.may]);
const ALIAS: Record<string, string> = AGENTS.alias;

/** A pixel mark's rows as one path, a run of squares per row (as tools/pixel-icons.mjs writes the icons). */
export function pixelPath(rows: string[]): string {
  let d = '';
  rows.forEach((r, y) => {
    for (let x = 0; x < r.length; ) {
      if (r[x] !== '#') {
        x++;
        continue;
      }
      let e = x;
      while (r[e] === '#') e++;
      d += `M${x} ${y}h${e - x}v1h${x - e}z`;
      x = e;
    }
  });
  return d;
}

/** A set as it is drawn: each mark's path, its keys known and its inks plain colours (a second guard after the check). */
interface Drawn {
  kind: 'pixel' | 'path';
  grid: number;
  stroke: number;
  d: Record<string, string>;
  ink: Record<string, { light: string; dark: string }>;
}
const drawn = new WeakMap<ThemeMarks, Drawn | null>();
function draw(s: ThemeMarks): Drawn | null {
  if (drawn.has(s)) return drawn.get(s)!;
  let out: Drawn | null = null;
  const pixel = s.kind === 'pixel';
  if ((pixel || s.kind === 'path') && Number.isInteger(s.grid) && s.grid >= 5 && s.grid <= 48 && s.agents?.acp && s.agents?.bot) {
    out = { kind: s.kind, grid: s.grid, stroke: pixel ? 0 : Math.max(0, Math.min(s.grid / 4, Number(s.stroke) || 0)), d: {}, ink: {} };
    for (const [k, m] of Object.entries(s.agents) as [string, ThemeMark][]) {
      if (!KNOWN.has(k)) continue;
      const d = pixel ? pixelPath(Array.isArray(m.rows) ? m.rows.filter((r) => typeof r === 'string' && /^[#.]*$/.test(r)) : []) : typeof m.d === 'string' && m.d.length <= 2000 && PATH.test(m.d) ? m.d : '';
      if (!d) continue;
      out.d[k] = d;
      if (m.ink && HEX.test(m.ink.light) && HEX.test(m.ink.dark)) out.ink[k] = { light: m.ink.light, dark: m.ink.dark };
    }
    if (!out.d.acp || !out.d.bot) out = null;
  }
  drawn.set(s, out);
  return out;
}

/** The set drawn now: the theme's own, else Phosphor's under pixel icons, else none (the agents' own marks). */
export function drawnSet(): Drawn | null {
  const s = marks.theme ?? (phos.pixel ? (phos.marks?.SET ?? null) : null);
  return s ? draw(s) : null;
}

/** An agent's key in a set: its id (an instance `claude~work` its agent's, `acp:goose` goose's), else its name, else
 *  an alias of either; acp's for any other (an ACP agent added by hand, or one the set gives none for). */
export function markKey(set: Drawn, agent: { id: string; name?: string } | undefined): string {
  if (!agent) return 'acp';
  const id = agent.id.split('~')[0].replace(/^acp:/, '').toLowerCase();
  const name = (agent.name ?? '').toLowerCase();
  for (const k of [id, ALIAS[id], name, ALIAS[name]]) if (k && k !== 'bot' && set.d[k]) return k;
  return 'acp';
}

/** Puts the theme's set on (from the look's queue, theme/looks.svelte.ts, as its icon set is). */
export function useMarks(t: { marks?: ThemeMarks | null }) {
  marks.theme = t.marks ?? null;
}

function sheet(s: Drawn | null): string {
  if (!s) return '';
  const vars = (mode: 'light' | 'dark') =>
    Object.entries(s.ink)
      .map(([k, i]) => `--mk-${k}:${i[mode]};`)
      .join('');
  return `:root{${vars('dark')}}:root[data-mode='light']{${vars('light')}}`;
}

if (typeof document !== 'undefined') {
  $effect.root(() => {
    $effect(() => {
      const s = drawnSet();
      const root = document.documentElement;
      let el = document.getElementById('lumen-marks') as HTMLStyleElement | null;
      if (!s) {
        el?.remove();
        root.removeAttribute('data-marks');
        return;
      }
      if (!el) {
        el = document.createElement('style');
        el.id = 'lumen-marks';
        document.head.appendChild(el);
      }
      const text = sheet(s);
      if (el.textContent !== text) el.textContent = text;
      root.setAttribute('data-marks', s.kind);
    });
  });
}
