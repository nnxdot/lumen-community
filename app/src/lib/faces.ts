// An agent's face: its mark and its colour (UI-RULES.md section 2). White initials at 4.5:1 or better.
import type { Agent } from './protocol/types';

const KNOWN: Record<string, string> = {
  'claude code': '#b55a34',
  claude: '#b55a34',
  codex: '#2b2f36',
  cursor: '#121212',
  opencode: '#3f7d5b',
  muse: '#9a6a1a',
  lumi: '#6d52a8',
  antigravity: '#3a5aa8',
  // r13-agents: Devin and Pi.
  devin: '#2f62b8',
  pi: '#a5513e',
  // The engine's demo agent (its scripted fake agent): a plain face.
  fake: '#56606b',
};
const CUSTOM = ['#56606b', '#a04a26'];

const seg = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter(undefined, { granularity: 'grapheme' }) : null;
const graphemes = (w: string) => (seg ? [...seg.segment(w)].map((g) => g.segment) : [...w]);
const letter = /\p{L}/u;

/** Letters only, from grapheme clusters: the first letter of the first and last words that have letters ("🦊 Fox" gives F). */
export function initials(name: string): string {
  const words = String(name || '').trim().split(/\s+/).filter((w) => letter.test(w));
  if (!words.length) return '?';
  const first = graphemes(words[0]).find((g) => letter.test(g)) ?? '';
  const last = words.length > 1 ? (graphemes(words[words.length - 1]).find((g) => letter.test(g)) ?? '') : '';
  return (first + last).toUpperCase();
}

export function markOf(agent: Pick<Agent, 'mark' | 'name'> | undefined): string {
  if (!agent) return '?';
  const m = (agent.mark || '').trim();
  return m && [...m].every((c) => letter.test(c)) ? m.toUpperCase().slice(0, 2) : initials(agent.name);
}

export function colourOf(agent: Pick<Agent, 'id' | 'name'> | undefined): string {
  if (!agent) return CUSTOM[0];
  // r11-more: another instance (`claude~work`) has its agent's colour.
  const key = agent.id.split('~')[0].replace(/^acp:/, '').toLowerCase();
  const byName = agent.name.toLowerCase();
  if (KNOWN[key]) return KNOWN[key];
  if (KNOWN[byName]) return KNOWN[byName];
  let h = 0;
  for (const c of agent.id) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return CUSTOM[h % CUSTOM.length];
}

// ---------- who has a picture (POLISH.md, way A, noted 2026-11-24) ----------

/** The agents whose own mark is in static/agents/ (static/agents/NOTICE says where each came from). */
const MARKS: Record<string, string> = {
  harness: 'prism', claude: 'claude', 'claude code': 'claude', codex: 'codex', opencode: 'opencode', cursor: 'cursor', antigravity: 'antigravity', muse: 'muse',
  // r13-agents: Devin (built in, through ACP) and Pi.
  devin: 'devin', pi: 'pi',
  // r11-more: the known ACP agents (screens/settings/acp-known.ts), by the id each is added under; the adapters for
  // Claude Code and Codex wear their agent's mark. Augment Code has none in the package: its letter.
  gemini: 'gemini', goose: 'goose', qwen: 'qwen', kimi: 'kimi', vibe: 'vibe', copilot: 'copilot', kiro: 'kiro', openhands: 'openhands',
  'claude-acp': 'claude', 'codex-acp': 'codex',
};
/** The file of an agent's own mark, or undefined (the Demo agent, an ACP agent added by hand): its letter then. */
export function agentMarkFile(agent: Pick<Agent, 'id' | 'name'> | undefined): string | undefined {
  if (!agent) return undefined;

  // r11-more: another instance (`claude~work`) has its agent's mark.
  const m = MARKS[agent.id.split('~')[0].replace(/^acp:/, '').toLowerCase()] ?? MARKS[agent.name.toLowerCase()];
  return m ? `/agents/${m}.svg` : undefined;
}
/** An agent's first letter, for its tile when it has no mark. */
export function firstLetter(name: string): string {
  const w = String(name || '').trim();
  const g = graphemes(w).find((c) => letter.test(c));
  return (g ?? '?').toUpperCase();
}

const lum = (h: string) => {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
/** The contrast of white on a colour. */
export const onWhite = (h: string) => 1.05 / (lum(h) + 0.05);
const tiles = new Map<string, string>();
/** A project tile's ground for its white letter: the project's colour, made darker only as far as white needs to hold
 *  4.5:1 on it (#2f9e8f, the engine's first colour, gives 3.4:1 as it is). */
export function tileColour(hex: string | undefined): string {
  const h = /^#[0-9a-f]{6}$/i.test(hex ?? '') ? hex!.toLowerCase() : '#56606b';
  let t = tiles.get(h);
  if (t) return t;
  t = h;
  for (let k = 0.94; onWhite(t) < 4.5 && k > 0.3; k -= 0.04) t = '#' + [1, 3, 5].map((i) => Math.round(parseInt(h.slice(i, i + 2), 16) * k).toString(16).padStart(2, '0')).join('');
  tiles.set(h, t);
  return t;
}
const names = new Map<string, string>();
const lightNames = new Map<string, string>();
/** The dark theme's card, pop-up, selected row and the message box's toolbar (src/lib/styles/dark.css), the grounds an
 *  agent's name sits on there (round 26: the approved base look, the chosen row the accent's tint). */
const DARK_GROUNDS = ['#1e1d1b', '#292724', '#19332d', '#2e2c29'];
/** The light theme's paper, the raised paper, the list's ground and a selected row (src/app.css, round 26). */
const LIGHT_GROUNDS = ['#fbfaf7', '#ffffff', '#eeebe4', '#d9ebe5'];
const cr = (a: string, b: string) => {
  const x = lum(a), y = lum(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
};
/** An agent's name in its colour (POLISH.md 7), at 4.5:1 on what it sits on: in light the tile's colour, made darker
 *  where the warm paper needs it; in dark the colour mixed towards white only as far as it needs to hold 4.5:1 on
 *  the dark card, the pop-up and a selected row (the darkest agents', Codex's and Cursor's, come out a light grey). */
export function nameColour(hex: string | undefined, dark: boolean): string {
  const t = tileColour(hex);
  if (!dark) {
    // The tile's colour holds 4.5:1 with white; on the warm paper (round 14) it is made darker only as far as it must
    // to hold 4.6:1 on the paper, the raised paper, the list and a selected row.
    let l = lightNames.get(t);
    if (l) return l;
    l = t;
    const c = [1, 3, 5].map((i) => parseInt(t.slice(i, i + 2), 16));
    for (let k = 0.97; LIGHT_GROUNDS.some((g) => cr(l!, g) < 4.6) && k > 0.3; k -= 0.03) l = '#' + c.map((v) => Math.round(v * k).toString(16).padStart(2, '0')).join('');
    lightNames.set(t, l);
    return l;
  }
  let n = names.get(t);
  if (n) return n;
  n = t;
  const rgb = [1, 3, 5].map((i) => parseInt(t.slice(i, i + 2), 16));
  for (let p = 0.04; DARK_GROUNDS.some((g) => cr(n!, g) < 4.6) && p <= 1; p += 0.04) n = '#' + rgb.map((v) => Math.round(v + (255 - v) * p).toString(16).padStart(2, '0')).join('');
  names.set(t, n);
  return n;
}
