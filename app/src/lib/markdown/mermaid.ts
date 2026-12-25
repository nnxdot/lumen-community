// A Mermaid flowchart in a reply (THREAD-01, the current Lumen's Graph.kt), read by Lumen's own reader: `graph` or
// `flowchart`, its direction, nodes with their shapes (`A[box]`, `B(round)`, `C{decision}`, `D((circle))`), arrows
// with their labels (`A -->|yes| B`, `A -- yes --> B`), chains (`A --> B --> C`) and `&` lists; subgraphs, classes,
// styles and clicks are passed by. Nothing of it runs: Mermaid itself is never loaded. Then laid out in layers (the
// longest path from where the flow starts, one pass to cross fewer lines), as there. Other kinds of Mermaid diagram
// show as their source.

export type Shape = 'box' | 'round' | 'diamond' | 'circle' | 'start' | 'end';
/** Round 15: `lines` are a class's members or an entity's fields, drawn under its name. */
export type GNode = { id: string; label: string; shape: Shape; lines?: string[] };
/** Round 15: what each end of a line draws (a class diagram's kinds of line); a flowchart's is an arrow at `to`. */
export type End = 'arrow' | 'tri' | 'dia' | 'odia' | 'none';
export type GEdge = { from: string; to: string; label?: string; dashed?: boolean; head?: End; tail?: End };
export type Graph = { nodes: GNode[]; edges: GEdge[]; dir: 'TD' | 'LR' };
export type Place = { layer: number; slot: number };

export const GRAPH_LIMITS = { nodes: 300, edges: 600, chars: 40000 };

const ARROW = /\s*(-->|---|-\.->|-\.-|==>|===|--x|--o|<-->|--\s+[^->|]+?\s+-->|==\s+[^=>|]+?\s+==>)\s*(?:\|([^|]*)\|)?\s*/;
const NODE = /^([A-Za-z0-9_\-.]+)\s*(\(\((.*)\)\)|\[\[(.*)\]\]|\[\((.*)\)\]|\[(.*)\]|\(\[(.*)\]\)|\((.*)\)|\{\{(.*)\}\}|\{(.*)\}|>(.*)\])?$/;

export function mermaid(source: string): Graph | null {
  if (source.length > GRAPH_LIMITS.chars) return null;
  const lines = source.split(/\n|;/).map((l) => l.trim()).filter((l) => l && !l.startsWith('%%'));
  const head = (lines[0] ?? '').toLowerCase();
  if (!/^(graph|flowchart)\b/.test(head)) return null;
  const dir = /\b(lr|rl)\b/.test(head) ? 'LR' : 'TD';
  const nodes: GNode[] = [];
  const index = new Map<string, number>();
  const edges: GEdge[] = [];
  const node = (raw: string): string | null => {
    const m = NODE.exec(raw.trim().replace(/:::\w+$/, ''));
    if (!m) return null;
    const id = m[1];
    let label = id,
      shape: Shape = 'box';
    if (m[2]) {
      const inner = m[3] ?? m[4] ?? m[5] ?? m[6] ?? m[7] ?? m[8] ?? m[9] ?? m[10] ?? m[11] ?? '';
      label = inner.trim().replace(/^["']|["']$/g, '').replace(/<br\s*\/?>/gi, ' ');
      shape = m[3] !== undefined ? 'circle' : m[10] !== undefined || m[9] !== undefined ? 'diamond' : m[8] !== undefined || m[7] !== undefined ? 'round' : 'box';
    }
    const k = index.get(id);
    if (k !== undefined) {
      if (m[2]) nodes[k] = { id, label, shape };
    } else {
      if (nodes.length >= GRAPH_LIMITS.nodes) return null;
      index.set(id, nodes.length);
      nodes.push({ id, label, shape });
    }
    return id;
  };
  for (const line of lines.slice(1)) {
    const lower = line.toLowerCase();
    if (/^(subgraph|end$|classdef|class |style |linkstyle|click |direction )/.test(lower)) continue;
    const parts: string[] = [];
    const links: { label?: string; dashed: boolean }[] = [];
    let rest = line;
    for (let guard = 0; guard < 200; guard++) {
      const m = ARROW.exec(rest);
      if (!m) break;
      parts.push(rest.slice(0, m.index));
      const words = /^--\s+(.+?)\s+-->$|^==\s+(.+?)\s+==>$/.exec(m[1]);
      links.push({ label: (m[2] ?? words?.[1] ?? words?.[2])?.trim() || undefined, dashed: m[1].includes('.') });
      rest = rest.slice(m.index + m[0].length);
    }
    parts.push(rest);
    let prev: string[] = [];
    parts.forEach((part, k) => {
      const ids = part.split('&').map((x) => node(x)).filter((x): x is string => !!x);
      if (k > 0) for (const a of prev) for (const b of ids) if (edges.length < GRAPH_LIMITS.edges) edges.push({ from: a, to: b, ...(links[k - 1].label ? { label: links[k - 1].label } : {}), ...(links[k - 1].dashed ? { dashed: true } : {}) });
      prev = ids;
    });
  }
  return nodes.length ? { nodes, edges, dir } : null;
}

/** A diagram from a chart's `nodes` and `edges` (Visual.svelte's `graph`), nodes an edge names added. */
export function graphOf(nodes: { id: string; label: string }[], edges: GEdge[], dir: string): Graph {
  const all: GNode[] = nodes.slice(0, GRAPH_LIMITS.nodes).map((n) => ({ id: n.id, label: n.label, shape: 'box' }));
  const have = new Set(all.map((n) => n.id));
  for (const e of edges.slice(0, GRAPH_LIMITS.edges)) for (const id of [e.from, e.to]) if (!have.has(id) && all.length < GRAPH_LIMITS.nodes) (have.add(id), all.push({ id, label: id, shape: 'box' }));
  return { nodes: all, edges: edges.slice(0, GRAPH_LIMITS.edges).filter((e) => have.has(e.from) && have.has(e.to)), dir: dir.toUpperCase() === 'LR' ? 'LR' : 'TD' };
}

/** Layers by the longest path from the roots (a cycle cut where it closes), then each layer ordered by its parents. */
export function layout(g: Graph): Map<string, Place> {
  const out = new Map<string, number>();
  const outs = new Map<string, string[]>();
  const reached = new Set<string>();
  const parents = new Map<string, string[]>();
  for (let i = 0; i < g.edges.length; i++) {
    const e = g.edges[i];
    let o = outs.get(e.from);
    if (!o) outs.set(e.from, (o = []));
    o.push(e.to);
    reached.add(e.to);
    let p = parents.get(e.to);
    if (!p) parents.set(e.to, (p = []));
    p.push(e.from);
  }
  let roots: string[] = [];
  for (let i = 0; i < g.nodes.length; i++) {
    const id = g.nodes[i].id;
    if (!reached.has(id)) roots.push(id);
  }
  if (!roots.length && g.nodes.length) roots = [g.nodes[0].id];
  // Iterative with enter/exit backtracking on a single path set: no recursion and no per-step Set cloning.
  let budget = 200000;
  const path = new Set<string>();
  const stackId: string[] = [];
  const stackDepth: number[] = [];
  for (let ri = 0; ri < roots.length; ri++) {
    stackId.push(roots[ri]);
    stackDepth.push(0);
    while (stackId.length && budget > 0) {
      const id = stackId.pop()!;
      const depth = stackDepth.pop()!;
      if (depth < 0) {
        path.delete(id);
        continue;
      }
      budget--;
      if (path.has(id) || (out.get(id) ?? -1) >= depth) continue;
      out.set(id, depth);
      const next = outs.get(id);
      if (next && next.length) {
        path.add(id);
        stackId.push(id);
        stackDepth.push(-1);
        for (let k = 0; k < next.length; k++) {
          stackId.push(next[k]);
          stackDepth.push(depth + 1);
        }
      }
    }
    path.clear();
    stackId.length = 0;
    stackDepth.length = 0;
  }
  const layers = new Map<number, string[]>();
  for (let i = 0; i < g.nodes.length; i++) {
    const id = g.nodes[i].id;
    let d = out.get(id);
    if (d === undefined) {
      d = 0;
      out.set(id, 0);
    }
    let l = layers.get(d);
    if (!l) layers.set(d, (l = []));
    l.push(id);
  }
  const slot = new Map<string, number>();
  const layerKeys = [...layers.keys()].sort((a, b) => a - b);
  for (let li = 0; li < layerKeys.length; li++) {
    const ids = layers.get(layerKeys[li])!;
    const ranked = new Array<{ id: string; c: number; k: number }>(ids.length);
    for (let k = 0; k < ids.length; k++) {
      const id = ids[k];
      const ps = parents.get(id);
      let sum = 0;
      let count = 0;
      if (ps) {
        for (let j = 0; j < ps.length; j++) {
          const s = slot.get(ps[j]);
          if (s !== undefined) {
            sum += s;
            count++;
          }
        }
      }
      ranked[k] = { id, c: count ? sum / count : k, k };
    }
    ranked.sort((a, b) => a.c - b.c || a.k - b.k);
    for (let k = 0; k < ranked.length; k++) slot.set(ranked[k].id, k);
  }
  const result = new Map<string, Place>();
  for (let i = 0; i < g.nodes.length; i++) {
    const id = g.nodes[i].id;
    result.set(id, { layer: out.get(id)!, slot: slot.get(id)! });
  }
  return result;
}
