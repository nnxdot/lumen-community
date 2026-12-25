// A history's graph (PANELS-20): each commit's lane and the lines that pass, join and leave its row, as git log
// --graph draws them, from commits in an order where a child comes before its parents. Pure; drawn by GraphCell.

export interface GraphIn {
  id: string;
  parents: string[];
}
/** A line in one row, in lane units: from (a, top) or (a, middle) to (b, middle) or (b, bottom). */
export interface Seg {
  from: number;
  to: number;
  /** 'top': the top half (from the row's top to its middle); 'bottom': the lower half; 'full': top to bottom. */
  half: 'top' | 'bottom' | 'full';
  /** The current branch's first-parent line. */
  main: boolean;
}
export interface GraphRow {
  col: number;
  /** How many lanes the row is wide. */
  width: number;
  segs: Seg[];
  /** The commit is on the current branch's first-parent line. */
  main: boolean;
  /** A merge (two parents or more). */
  merge: boolean;
}

/** Lanes for every commit. `head` is the current branch's tip (its first-parent line is the main one). */
export function layout(commits: readonly GraphIn[], head?: string): GraphRow[] {
  const lanes: (string | null)[] = [];
  // The ids on HEAD's first-parent line.
  const mainLine = new Set<string>();
  if (head) {
    const by = new Map(commits.map((c) => [c.id, c]));
    let at: string | undefined = head;
    while (at && !mainLine.has(at)) {
      mainLine.add(at);
      at = by.get(at)?.parents[0];
    }
  }
  const rows: GraphRow[] = [];
  for (const c of commits) {
    let col = lanes.indexOf(c.id);
    const fresh = col < 0;
    if (fresh) {
      col = lanes.indexOf(null);
      if (col < 0) col = lanes.push(null) - 1;
    }
    const segs: Seg[] = [];
    const isMain = mainLine.has(c.id);
    // Lines from the row above: one into this commit's lane, others that join it, the rest passing by.
    lanes.forEach((id, i) => {
      if (id === null) return;
      if (id === c.id) segs.push({ from: i, to: col, half: 'top', main: isMain && i === col });
    });
    for (let i = 0; i < lanes.length; i++) if (lanes[i] === c.id && i !== col) lanes[i] = null;
    const passing: number[] = [];
    lanes.forEach((id, i) => {
      if (id !== null && i !== col) passing.push(i);
    });
    // Its parents: the first keeps its lane; another takes a lane already waiting for it, or a free one.
    lanes[col] = c.parents[0] ?? null;
    const firstMain = isMain && !!c.parents[0] && mainLine.has(c.parents[0]);
    if (c.parents[0]) segs.push({ from: col, to: col, half: 'bottom', main: firstMain });
    for (const p of c.parents.slice(1)) {
      let j = lanes.indexOf(p);
      if (j < 0) {
        j = lanes.indexOf(null);
        if (j < 0) j = lanes.push(null) - 1;
        lanes[j] = p;
      }
      segs.push({ from: col, to: j, half: 'bottom', main: false });
    }
    for (const i of passing) segs.push({ from: i, to: i, half: 'full', main: false });
    while (lanes.length && lanes[lanes.length - 1] === null) lanes.pop();
    const width = Math.max(col + 1, lanes.length, ...segs.map((s) => Math.max(s.from, s.to) + 1));
    rows.push({ col, width, segs, main: isMain, merge: c.parents.length > 1 });
    void fresh;
  }
  return rows;
}

// One scale for the entire history, including lanes that only pass through a row.
// The 74px gutter reserves the same space as six ordinary lanes on a narrow phone.
export function lanePitch(lanes: number) {
  return Math.min(12, 60 / Math.max(1, lanes - 1));
}

/** A row's lines as SVG path data, with lanes `w` px apart and the row `h` px tall, the first lane at `x0`. */
export function pathsOf(r: GraphRow, w: number, h: number, x0: number): { d: string; main: boolean }[] {
  const x = (i: number) => x0 + i * w;
  const mid = h / 2;
  return r.segs.map((s) => {
    if (s.half === 'full') return { d: `M${x(s.from)} 0V${h}`, main: s.main };
    const [y0, y1] = s.half === 'top' ? [0, mid] : [mid, h];
    if (s.from === s.to) return { d: `M${x(s.from)} ${y0}V${y1}`, main: s.main };
    // A curve from one lane to another, as git's slashes are, rounded.
    const k = (y1 - y0) / 2;
    return { d: `M${x(s.from)} ${y0}C${x(s.from)} ${y0 + k} ${x(s.to)} ${y1 - k} ${x(s.to)} ${y1}`, main: s.main };
  });
}
