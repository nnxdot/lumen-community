// Round 15, lane visuals (part 5; Sam: "other kinds too"): Mermaid beyond flowcharts, read by Lumen's own readers as
// mermaid.ts reads a flowchart. Nothing of it runs and Mermaid itself is never loaded. State, class and ER diagrams
// and mind maps become a graph laid out in layers (mermaid.ts `layout`, drawn by Diagram.svelte); a sequence diagram
// and a Gantt chart are read into their own small shapes (drawn by DiagramSeq.svelte and DiagramGantt.svelte); a pie
// and a timeline become a chart's data (Visual.svelte draws them). What a reader does not know is passed by; one that
// finds nothing to draw returns null and the source shows.
import { GRAPH_LIMITS, mermaid, type End, type GEdge, type GNode, type Graph } from './mermaid';

export type Seq = {
  actors: { id: string; label: string; person: boolean }[];
  rows: SeqRow[];
};
export type SeqRow =
  | { k: 'msg'; from: string; to: string; text: string; dashed: boolean; head: 'arrow' | 'open' | 'cross' | 'none' }
  | { k: 'note'; over: string[]; side: 'left' | 'right' | 'over'; text: string }
  | { k: 'open'; what: string; text: string }
  | { k: 'else'; text: string }
  | { k: 'close' };
export type Gantt = { title?: string; tasks: { name: string; section: string; from: number; to: number; tag: 'done' | 'active' | 'crit' | 'milestone' | '' }[] };
export type Read =
  | { kind: 'flowchart' | 'state' | 'class' | 'er' | 'mindmap'; graph: Graph }
  | { kind: 'sequence'; seq: Seq }
  | { kind: 'gantt'; gantt: Gantt }
  | { kind: 'pie' | 'timeline'; chart: string };

const MAX_ROWS = 400;

const linesOf = (src: string) => src.split('\n').map((l) => l.replace(/%%.*$/, '').replace(/\r$/, ''));
const clean = (s: string) => s.trim().replace(/^["']|["']$/g, '').replace(/<br\s*\/?>/gi, ' ');

/** Any Mermaid diagram Lumen draws, or null. */
export function readMermaid(source: string): Read | null {
  if (source.length > GRAPH_LIMITS.chars) return null;
  const first = linesOf(source).map((l) => l.trim()).find((l) => l) ?? '';
  const head = first.toLowerCase();
  if (/^(graph|flowchart)\b/.test(head)) {
    const g = mermaid(source);
    return g ? { kind: 'flowchart', graph: g } : null;
  }
  const w = (g: Graph | null, kind: 'state' | 'class' | 'er' | 'mindmap'): Read | null => (g && g.nodes.length ? { kind, graph: g } : null);
  if (head.startsWith('statediagram')) return w(state(source), 'state');
  if (head.startsWith('classdiagram')) return w(klass(source), 'class');
  if (head.startsWith('erdiagram')) return w(er(source), 'er');
  if (head.startsWith('mindmap')) return w(mindmap(source), 'mindmap');
  if (head.startsWith('sequencediagram')) {
    const s = sequence(source);
    return s.actors.length ? { kind: 'sequence', seq: s } : null;
  }
  if (head.startsWith('gantt')) {
    const g = gantt(source);
    return g.tasks.length ? { kind: 'gantt', gantt: g } : null;
  }
  if (head.startsWith('pie')) return pie(source);
  if (head.startsWith('timeline')) return timeline(source);
  return null;
}

/** A graph being built: nodes in the order first named, capped. */
class Builder {
  nodes: GNode[] = [];
  edges: GEdge[] = [];
  at = new Map<string, number>();
  constructor(public dir: 'TD' | 'LR' = 'TD') {}
  node(id: string, label = id, shape: GNode['shape'] = 'box'): GNode | null {
    const k = this.at.get(id);
    if (k !== undefined) return this.nodes[k];
    if (this.nodes.length >= GRAPH_LIMITS.nodes) return null;
    const n: GNode = { id, label, shape };
    this.at.set(id, this.nodes.length);
    this.nodes.push(n);
    return n;
  }
  edge(e: GEdge) {
    if (this.edges.length < GRAPH_LIMITS.edges && this.at.has(e.from) && this.at.has(e.to)) this.edges.push(e);
  }
  graph(): Graph {
    return { nodes: this.nodes, edges: this.edges, dir: this.dir };
  }
}

function direction(src: string): 'TD' | 'LR' {
  return /^\s*direction\s+(LR|RL)\b/im.test(src) ? 'LR' : 'TD';
}

// ---------- stateDiagram ----------
function state(src: string): Graph {
  const b = new Builder(direction(src));
  const named = (raw: string, side: 'from' | 'to') => {
    const t = raw.trim();
    if (t === '[*]') return side === 'from' ? (b.node('[start]', '', 'start'), '[start]') : (b.node('[end]', '', 'end'), '[end]');
    const id = t.replace(/:::\w+$/, '');
    b.node(id, id, 'round');
    return id;
  };
  for (const raw of linesOf(src).slice(1)) {
    const l = raw.trim();
    if (!l || /^(direction|note|end note|classDef|class |\}|--$)/i.test(l)) continue;
    let m = /^state\s+"([^"]+)"\s+as\s+([\w.-]+)/i.exec(l);
    if (m) {
      const n = b.node(m[2], m[2], 'round');
      if (n) n.label = m[1];
      continue;
    }
    m = /^state\s+([\w.-]+)\s*(<<\w+>>)?\s*\{?$/i.exec(l);
    if (m) {
      const n = b.node(m[1], m[1], m[2] && /choice/i.test(m[2]) ? 'diamond' : 'round');
      if (n && m[2] && /choice/i.test(m[2])) n.shape = 'diamond';
      continue;
    }
    m = /^(.+?)\s*-->\s*(.+?)(?:\s*:\s*(.*))?$/.exec(l);
    if (m) {
      const a = named(m[1], 'from'),
        c = named(m[2], 'to');
      b.edge({ from: a, to: c, ...(m[3] ? { label: clean(m[3]) } : {}) });
      continue;
    }
    m = /^([\w.-]+)\s*:\s*(.+)$/.exec(l);
    if (m) {
      const n = b.node(m[1], m[1], 'round');
      if (n) n.lines = [...(n.lines ?? []), clean(m[2])].slice(0, 6);
    }
  }
  return b.graph();
}

// ---------- classDiagram ----------
const REL = /^([\w.$-]+)\s*(?:"([^"]*)")?\s*(<\|--|\*--|o--|<--|<\.\.|<\|\.\.|--\|>|--\*|--o|-->|\.\.>|\.\.\|>|--|\.\.)\s*(?:"([^"]*)")?\s*([\w.$-]+)\s*(?::\s*(.*))?$/;
function ends(rel: string): { tail: End; head: End; dashed: boolean } {
  const end = (s: string): End => (s.includes('|') ? 'tri' : s.includes('*') ? 'dia' : s.includes('o') ? 'odia' : s.includes('<') || s.includes('>') ? 'arrow' : 'none');
  const left = rel.match(/^[<|*o]+/)?.[0] ?? '';
  const right = rel.match(/[>|*o]+$/)?.[0] ?? '';
  return { tail: end(left), head: end(right), dashed: rel.includes('..') };
}
function klass(src: string): Graph {
  const b = new Builder(direction(src));
  let open: GNode | null = null;
  const member = (n: GNode | null, text: string) => n && (n.lines = [...(n.lines ?? []), clean(text)].slice(0, 12));
  for (const raw of linesOf(src).slice(1)) {
    const l = raw.trim();
    if (!l) continue;
    if (open) {
      if (l.startsWith('}')) open = null;
      else member(open, l);
      continue;
    }
    if (/^(direction|note|classDef|style|cssClass|click|callback|link)\b/i.test(l)) continue;
    let m = /^class\s+([\w.$-]+)(?:~([^~]+)~)?(?:\s*\["([^"]+)"\])?\s*(\{)?\s*(\})?$/.exec(l);
    if (m) {
      const n = b.node(m[1], m[3] ?? (m[2] ? `${m[1]}<${m[2]}>` : m[1]));
      if (m[4] && !m[5]) open = n;
      continue;
    }
    m = REL.exec(l);
    if (m) {
      b.node(m[1]);
      b.node(m[5]);
      const e = ends(m[3]);
      const card = [m[2], m[4]].filter(Boolean).join(' to ');
      const label = [m[6] ? clean(m[6]) : '', card].filter(Boolean).join(', ');
      b.edge({ from: m[1], to: m[5], ...(label ? { label } : {}), dashed: e.dashed, head: e.head, tail: e.tail });
      continue;
    }
    m = /^([\w.$-]+)\s*:\s*(.+)$/.exec(l);
    if (m) member(b.node(m[1]), m[2]);
    else if (/^<<\w+>>\s+[\w.$-]+$/.test(l)) {
      const [tag, id] = l.split(/\s+/);
      member(b.node(id), tag);
    }
  }
  return b.graph();
}

// ---------- erDiagram ----------
const CARD: Record<string, string> = { '||': 'one', '|o': 'zero or one', 'o|': 'zero or one', '}|': 'one or more', '|{': 'one or more', '}o': 'zero or more', 'o{': 'zero or more' };
function er(src: string): Graph {
  const b = new Builder(direction(src));
  let open: GNode | null = null;
  for (const raw of linesOf(src).slice(1)) {
    const l = raw.trim();
    if (!l) continue;
    if (open) {
      if (l.startsWith('}')) open = null;
      else {
        const w = l.split(/\s+/);
        const keys = w.slice(2).filter((x) => /^(PK|FK|UK)$/.test(x.replace(/,$/, '')));
        open.lines = [...(open.lines ?? []), `${w[1] ?? ''} ${w[0] ?? ''}${keys.length ? ' ' + keys.join(' ') : ''}`.trim()].slice(0, 12);
      }
      continue;
    }
    let m = /^([\w.-]+|"[^"]+")\s*(?:\[\s*"?([^"\]]+)"?\s*\])?\s*\{$/.exec(l);
    if (m) {
      open = b.node(clean(m[1]), m[2] ?? clean(m[1]));
      continue;
    }
    m = /^([\w.-]+|"[^"]+")\s*([|}o][|o])(--|\.\.)([|o][|{o])\s*([\w.-]+|"[^"]+")\s*(?::\s*(.*))?$/.exec(l);
    if (m) {
      const a = clean(m[1]),
        c = clean(m[5]);
      b.node(a);
      b.node(c);
      const card = `${CARD[m[2]] ?? ''} to ${CARD[m[4]] ?? ''}`.trim();
      b.edge({ from: a, to: c, label: [m[6] ? clean(m[6]) : '', card].filter(Boolean).join(', '), dashed: m[3] === '..', head: 'none' });
      continue;
    }
    m = /^([\w.-]+)$/.exec(l);
    if (m) b.node(m[1]);
  }
  return b.graph();
}

// ---------- mindmap ----------
function mindmap(src: string): Graph {
  const b = new Builder('LR');
  const stack: { depth: number; id: string }[] = [];
  let k = 0;
  for (const raw of linesOf(src).slice(1)) {
    if (!raw.trim() || /^\s*::icon\(/.test(raw)) continue;
    const depth = raw.length - raw.trimStart().length;
    const t = raw.trim().replace(/:::.*$/, '');
    const m = /^([\w-]*)\s*(\(\((.*)\)\)|\(\-(.*)\-\)|\)\)(.*)\(\(|\{\{(.*)\}\}|\[(.*)\]|\((.*)\)|\)(.*)\()?$/.exec(t);
    const label = clean(m && m[2] ? (m[3] ?? m[4] ?? m[5] ?? m[6] ?? m[7] ?? m[8] ?? m[9] ?? '') : t);
    const shape: GNode['shape'] = m?.[3] !== undefined ? 'circle' : m?.[8] !== undefined || m?.[4] !== undefined ? 'round' : m?.[6] !== undefined ? 'diamond' : 'box';
    const id = `m${k++}`;
    if (!b.node(id, label || t, stack.length ? shape : 'circle')) break;
    while (stack.length && stack[stack.length - 1].depth >= depth) stack.pop();
    if (stack.length) b.edge({ from: stack[stack.length - 1].id, to: id, head: 'none' });
    stack.push({ depth, id });
  }
  return b.graph();
}

// ---------- sequenceDiagram ----------
const ARROWS: [RegExp, { dashed: boolean; head: 'arrow' | 'open' | 'cross' | 'none' }][] = [
  [/-->>/, { dashed: true, head: 'arrow' }],
  [/->>/, { dashed: false, head: 'arrow' }],
  [/--x/, { dashed: true, head: 'cross' }],
  [/-x/, { dashed: false, head: 'cross' }],
  [/--\)/, { dashed: true, head: 'open' }],
  [/-\)/, { dashed: false, head: 'open' }],
  [/-->/, { dashed: true, head: 'none' }],
  [/->/, { dashed: false, head: 'none' }],
];
export function sequence(src: string): Seq {
  const actors: Seq['actors'] = [];
  const rows: SeqRow[] = [];
  const actor = (id: string, label = id, person = false) => {
    const a = actors.find((x) => x.id === id);
    if (a) return a;
    if (actors.length >= 40) return null;
    const n = { id, label, person };
    actors.push(n);
    return n;
  };
  let depth = 0;
  for (const raw of linesOf(src).slice(1)) {
    const l = raw.trim();
    if (!l || rows.length >= MAX_ROWS) continue;
    let m = /^(participant|actor)\s+(.+?)(?:\s+as\s+(.+))?$/i.exec(l);
    if (m) {
      const a = actor(clean(m[2]), clean(m[3] ?? m[2]), m[1].toLowerCase() === 'actor');
      if (a && m[3]) a.label = clean(m[3]);
      continue;
    }
    m = /^note\s+(left of|right of|over)\s+([^:]+):\s*(.*)$/i.exec(l);
    if (m) {
      const over = m[2].split(',').map((x) => clean(x)).filter((x) => actor(x));
      if (over.length) rows.push({ k: 'note', over, side: m[1].toLowerCase().startsWith('left') ? 'left' : m[1].toLowerCase().startsWith('right') ? 'right' : 'over', text: clean(m[3]) });
      continue;
    }
    m = /^(loop|alt|opt|par|critical|break|rect)\b\s*(.*)$/i.exec(l);
    if (m) {
      if (depth < 8) rows.push({ k: 'open', what: m[1].toLowerCase(), text: m[1].toLowerCase() === 'rect' ? '' : clean(m[2]) });
      depth++;
      continue;
    }
    m = /^(else|and|option)\b\s*(.*)$/i.exec(l);
    if (m) {
      if (depth > 0 && depth <= 8) rows.push({ k: 'else', text: clean(m[2]) });
      continue;
    }
    if (/^end$/i.test(l)) {
      if (depth > 0 && depth <= 8) rows.push({ k: 'close' });
      depth = Math.max(0, depth - 1);
      continue;
    }
    if (/^(autonumber|activate|deactivate|title|box|links?|create|destroy)\b/i.test(l)) continue;
    const msg = /^([^:]+?)\s*(-->>|->>|--x|-x|--\)|-\)|-->|->)\s*[+-]?\s*([^:]+?)\s*:\s*(.*)$/.exec(l);
    if (msg) {
      const a = actor(clean(msg[1])),
        c = actor(clean(msg[3]));
      const kind = ARROWS.find(([re]) => re.source.replace(/\\/g, '') === msg[2])?.[1] ?? { dashed: false, head: 'arrow' as const };
      if (a && c) rows.push({ k: 'msg', from: a.id, to: c.id, text: clean(msg[4]), dashed: kind.dashed, head: kind.head });
    }
  }
  while (depth-- > 0) rows.push({ k: 'close' });
  return { actors, rows };
}

// ---------- gantt ----------
const DAY = 86_400_000;
function date(s: string): number | null {
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[ T](\d{1,2}):(\d{2}))?$/.exec(s.trim());
  if (!m) return null;
  return Date.UTC(+m[1], +m[2] - 1, +m[3], +(m[4] ?? 0), +(m[5] ?? 0));
}
function length(s: string): number | null {
  const m = /^(\d+(?:\.\d+)?)\s*(ms|s|m|h|d|w)$/i.exec(s.trim());
  if (!m) return null;
  const unit = { ms: 1, s: 1000, m: 60_000, h: 3_600_000, d: DAY, w: 7 * DAY }[m[2].toLowerCase() as 'd'];
  return +m[1] * unit;
}
export function gantt(src: string): Gantt {
  const out: Gantt = { tasks: [] };
  const ids = new Map<string, { from: number; to: number }>();
  let section = '';
  let last: number | null = null;
  for (const raw of linesOf(src).slice(1)) {
    const l = raw.trim();
    if (!l || out.tasks.length >= MAX_ROWS) continue;
    let m = /^title\s+(.+)$/i.exec(l);
    if (m) {
      out.title = clean(m[1]);
      continue;
    }
    if (/^(dateformat|axisformat|tickinterval|excludes|includes|todaymarker|weekday)\b/i.test(l)) continue;
    m = /^section\s+(.+)$/i.exec(l);
    if (m) {
      section = clean(m[1]);
      continue;
    }
    m = /^([^:]+):\s*(.+)$/.exec(l);
    if (!m) continue;
    const parts = m[2].split(',').map((x) => x.trim()).filter(Boolean);
    const tags = new Set<string>();
    while (parts.length && /^(done|active|crit|milestone)$/i.test(parts[0])) tags.add(parts.shift()!.toLowerCase());
    let id: string | null = null;
    if (parts.length >= 2 && !date(parts[0]) && !/^after\s/i.test(parts[0]) && !length(parts[0])) id = parts.shift()!;
    else if (parts.length === 3) id = parts.shift()!;
    let from: number | null = null;
    let to: number | null = null;
    if (parts.length >= 2) {
      from = startOf(parts[0], ids, last);
      to = date(parts[1]) ?? (from !== null && length(parts[1]) !== null ? from + length(parts[1])! : null);
    } else if (parts.length === 1) {
      from = last;
      to = from !== null ? (length(parts[0]) !== null ? from + length(parts[0])! : date(parts[0])) : null;
    }
    if (from === null || to === null || !(to >= from)) continue;
    if (tags.has('milestone')) to = from;
    if (id) ids.set(id, { from, to });
    last = to;
    const tag = tags.has('milestone') ? 'milestone' : tags.has('crit') ? 'crit' : tags.has('active') ? 'active' : tags.has('done') ? 'done' : '';
    out.tasks.push({ name: clean(m[1]), section, from, to, tag });
  }
  return out;
}
function startOf(s: string, ids: Map<string, { from: number; to: number }>, last: number | null): number | null {
  const after = /^after\s+(.+)$/i.exec(s);
  if (after) {
    const ends = after[1].split(/\s+/).map((x) => ids.get(x)?.to).filter((x): x is number => x !== undefined);
    return ends.length ? Math.max(...ends) : last;
  }
  return date(s);
}

// ---------- pie and timeline: a chart's data ----------
function pie(src: string): Read | null {
  let title: string | undefined;
  const data: { label: string; value: number }[] = [];
  for (const raw of linesOf(src)) {
    const l = raw.trim();
    const t = /^(?:pie\s+(?:showData\s+)?)?title\s+(.+)$/i.exec(l);
    if (t) title = clean(t[1]);
    const m = /^"([^"]+)"\s*:\s*(-?\d+(?:\.\d+)?)$/.exec(l);
    if (m && data.length < 200) data.push({ label: m[1], value: +m[2] });
  }
  return data.length ? { kind: 'pie', chart: JSON.stringify({ type: 'pie', title, data }) } : null;
}
function timeline(src: string): Read | null {
  let title: string | undefined;
  let section = '';
  const data: { label: string; detail: string }[] = [];
  let at: { label: string; detail: string } | null = null;
  for (const raw of linesOf(src).slice(1)) {
    const l = raw.trim();
    if (!l) continue;
    let m = /^title\s+(.+)$/i.exec(l);
    if (m) {
      title = clean(m[1]);
      continue;
    }
    m = /^section\s+(.+)$/i.exec(l);
    if (m) {
      section = clean(m[1]);
      continue;
    }
    const parts = l.split(/\s+:\s+|^:\s*/).map((x) => clean(x));
    if (l.startsWith(':') && at) {
      at.detail += (at.detail ? ', ' : '') + parts.filter(Boolean).join(', ');
      continue;
    }
    if (data.length >= 200) continue;
    at = { label: (section ? section + ', ' : '') + parts[0], detail: parts.slice(1).join(', ') };
    data.push(at);
  }
  return data.length ? { kind: 'timeline', chart: JSON.stringify({ type: 'timeline', title, data }) } : null;
}
