// Which words changed between a removed line and the added line that takes its place (POLISH.md 31): a real
// word-level diff (the longest common run of tokens, by dynamic programming), not a shared prefix and suffix. It is
// worked out only for the lines a review draws (each pair once, when either line is first on screen), and never for a
// long line: past MAX_CHARS characters, or MAX_CELLS token pairs, the line shows without marks.

/** The longest line compared, in characters. */
export const MAX_CHARS = 500;
/** The most token pairs compared (a table of this many cells, 2 bytes each). */
export const MAX_CELLS = 40_000;

export interface Seg {
  t: string;
  /** Changed: marked. */
  m: boolean;
}

/** Words, runs of space, and each other character alone. */
const TOKEN = /[\p{L}\p{N}_]+|\s+|[^\p{L}\p{N}_\s]/gu;

/** Reusable DP table (MAX_CELLS * 2 bytes = 80 KB) to avoid allocating a typed array per diff line pair. */
const DP = new Uint16Array(MAX_CELLS);

const isAsciiWs = (cc: number) => cc === 32 || cc === 9 || cc === 10 || cc === 13 || cc === 11 || cc === 12;
const isAsciiWord = (cc: number) => (cc >= 65 && cc <= 90) || (cc >= 97 && cc <= 122) || (cc >= 48 && cc <= 57) || cc === 95;

/** Tokenizes a line and counts non-whitespace characters in one pass, with a zero-regex fast path for ASCII. */
function tokenize(s: string): { toks: string[]; ws: Uint8Array; nonWs: number } {
  const len = s.length;
  const toks: string[] = [];
  const wsList: number[] = [];
  let nonWs = 0;
  let i = 0;
  while (i < len) {
    const cc = s.charCodeAt(i);
    if (cc >= 128) {
      const m = s.match(TOKEN) ?? [];
      const ws = new Uint8Array(m.length);
      let nw = 0;
      for (let k = 0; k < m.length; k++) {
        const t = m[k];
        if (!t.trim()) ws[k] = 1;
        else nw += t.length;
      }
      return { toks: m, ws, nonWs: nw };
    }
    if (isAsciiWord(cc)) {
      let j = i + 1;
      while (j < len) {
        const c2 = s.charCodeAt(j);
        if (c2 >= 128) break;
        if (!isAsciiWord(c2)) break;
        j++;
      }
      if (j < len && s.charCodeAt(j) >= 128) {
        const m = s.match(TOKEN) ?? [];
        const ws = new Uint8Array(m.length);
        let nw = 0;
        for (let k = 0; k < m.length; k++) {
          const t = m[k];
          if (!t.trim()) ws[k] = 1;
          else nw += t.length;
        }
        return { toks: m, ws, nonWs: nw };
      }
      toks.push(s.slice(i, j));
      wsList.push(0);
      nonWs += j - i;
      i = j;
    } else if (isAsciiWs(cc)) {
      let j = i + 1;
      while (j < len) {
        const c2 = s.charCodeAt(j);
        if (c2 >= 128) break;
        if (!isAsciiWs(c2)) break;
        j++;
      }
      if (j < len && s.charCodeAt(j) >= 128) {
        const m = s.match(TOKEN) ?? [];
        const ws = new Uint8Array(m.length);
        let nw = 0;
        for (let k = 0; k < m.length; k++) {
          const t = m[k];
          if (!t.trim()) ws[k] = 1;
          else nw += t.length;
        }
        return { toks: m, ws, nonWs: nw };
      }
      toks.push(s.slice(i, j));
      wsList.push(1);
      i = j;
    } else {
      toks.push(s[i]);
      wsList.push(0);
      nonWs++;
      i++;
    }
  }
  const ws = new Uint8Array(wsList.length);
  for (let k = 0; k < wsList.length; k++) ws[k] = wsList[k];
  return { toks, ws, nonWs };
}

const joins = (t: string) => (t.length <= 2 && !/\s/.test(t)) || /^\s{1,2}$/.test(t);

function buildSegs(t: string[], ws: Uint8Array, keep: Uint8Array): Seg[] {
  // A line's indentation is never marked: a change of indent alone is not a change of words.
  const n = t.length;
  for (let i = 0; i < n && ws[i]; i++) keep[i] = 1;
  const out: Seg[] = [];
  let i = 0;
  while (i < n) {
    const m = !keep[i];
    let j = i + 1;
    while (j < n && !keep[j] === m) j++;
    out.push({ t: j === i + 1 ? t[i] : t.slice(i, j).join(''), m });
    i = j;
  }
  // A short unchanged run between two changes joins them, so a phrase reads as one: a space or two, or one or two
  // marks with no space (a dot, a bracket); not " = ", which separates.
  if (out.length >= 3) {
    let w = 0;
    for (let r = 0; r < out.length; r++) {
      const cur = out[r];
      if (w >= 2 && cur.m && !out[w - 1].m && out[w - 2].m && joins(out[w - 1].t)) {
        out[w - 2].t += out[w - 1].t + cur.t;
        w -= 1;
      } else {
        out[w++] = cur;
      }
    }
    out.length = w;
  }
  return out;
}

/** The two lines cut into marked and unmarked runs, or null when there is nothing worth marking: the lines are the
 *  same, too long to compare, or share too little for marks to help (under a third of the shorter line). */
export function wordDiff(a: string, b: string): [Seg[], Seg[]] | null {
  if (a === b || a.length > MAX_CHARS || b.length > MAX_CHARS) return null;
  const ta = tokenize(a);
  const tb = tokenize(b);
  const x = ta.toks,
    y = tb.toks;
  const n = x.length,
    m = y.length;
  if (!n || !m || (n + 1) * (m + 1) > MAX_CELLS) return null;

  const kx = new Uint8Array(n);
  const ky = new Uint8Array(m);
  let same = 0;

  // Common prefix: identical to greedy forward LCS traceback.
  let p = 0;
  const minLen = n < m ? n : m;
  while (p < minLen && x[p] === y[p]) {
    kx[p] = 1;
    ky[p] = 1;
    if (!ta.ws[p]) same += x[p].length;
    p++;
  }

  // Common suffix disjoint from the remaining middle: guaranteed identical LCS & tie-breaking.
  let s = 0;
  const maxS = minLen - p;
  while (s < maxS && x[n - 1 - s] === y[m - 1 - s]) s++;
  if (s > 0) {
    const mid = new Set<string>();
    for (let i = p; i < n - s; i++) mid.add(x[i]);
    for (let j = p; j < m - s; j++) mid.add(y[j]);
    let start = n - s;
    for (let k = start; k < n; k++) {
      if (mid.has(x[k])) {
        for (let u = start; u <= k; u++) mid.add(x[u]);
        start = k + 1;
      }
    }
    s = n - start;
    for (let k = 0; k < s; k++) {
      const xi = n - s + k;
      const yi = m - s + k;
      kx[xi] = 1;
      ky[yi] = 1;
      if (!ta.ws[xi]) same += x[xi].length;
    }
  }

  const rn = n - p - s;
  const rm = m - p - s;
  if (rn > 0 && rm > 0) {
    // L[i][j]: the longest common run of x[p+i..p+rn) and y[p+j..p+rm), in tokens.
    const w = rm + 1;
    DP.fill(0, rn * w, (rn + 1) * w);
    for (let i = rn - 1; i >= 0; i--) {
      const xi = x[p + i];
      const row = i * w;
      const nextRow = row + w;
      DP[row + rm] = 0;
      for (let j = rm - 1; j >= 0; j--) {
        if (xi === y[p + j]) {
          DP[row + j] = DP[nextRow + j + 1] + 1;
        } else {
          const down = DP[nextRow + j];
          const right = DP[row + j + 1];
          DP[row + j] = down > right ? down : right;
        }
      }
    }
    for (let i = 0, j = 0; i < rn && j < rm; ) {
      if (x[p + i] === y[p + j]) {
        kx[p + i] = 1;
        ky[p + j] = 1;
        if (!ta.ws[p + i]) same += x[p + i].length;
        i++;
        j++;
      } else if (DP[(i + 1) * w + j] >= DP[i * w + j + 1]) i++;
      else j++;
    }
  }

  const shorter = ta.nonWs < tb.nonWs ? ta.nonWs : tb.nonWs;
  if (same * 3 < shorter) return null;
  const sa = buildSegs(x, ta.ws, kx),
    sb = buildSegs(y, tb.ws, ky);
  if (!sa.some((seg) => seg.m) && !sb.some((seg) => seg.m)) return null;
  return [sa, sb];
}

/** For each removed line, the added line paired with it: in a run of removed lines followed by a run of added ones,
 *  the first with the first, the second with the second. Line indexes of `kinds`. */
export function pairLines(kinds: readonly string[]): Map<number, number> {
  const pairs = new Map<number, number>();
  for (let i = 0; i < kinds.length; ) {
    if (kinds[i] !== 'del') {
      i++;
      continue;
    }
    const d0 = i;
    while (i < kinds.length && kinds[i] === 'del') i++;
    const a0 = i;
    while (i < kinds.length && kinds[i] === 'add') i++;
    for (let k = 0; k < Math.min(a0 - d0, i - a0); k++) pairs.set(d0 + k, a0 + k);
  }
  return pairs;
}
