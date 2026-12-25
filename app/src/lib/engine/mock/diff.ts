// Diff lines for the mock's reviews: real ones when a data set gives them, otherwise made from the path and counts.
import type { DiffLine } from '../../protocol/types';
import type { ReviewFileSpec } from './world';

const hash = (s: string) => {
  let h = 7;
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) % 1000003;
  return h;
};

const WORDS = ['value', 'window', 'left', 'label', 'state', 'count', 'row', 'page', 'item', 'store', 'limit', 'reset', 'used', 'name'];

function codeLine(path: string, i: number, kind: 'context' | 'add' | 'del'): string {
  const h = hash(path + i);
  const w = (k: number) => WORDS[(h + k * 7) % WORDS.length];
  const ind = '    '.repeat(1 + (h % 3));
  if (path.endsWith('.py')) return `${ind}${w(1)}_${w(2)} = self.${w(3)}(${kind === 'add' ? w(4) + ', ' : ''}${w(5)})`;
  if (path.endsWith('.md')) return `The ${w(1)} ${w(2)} now shows its ${w(3)}${kind === 'add' ? ' and its ' + w(4) : ''}.`;
  if (path.endsWith('.json') || path.endsWith('.strings') || path.endsWith('xcstrings')) return `  "${w(1)}.${w(2)}": "${w(3)} ${w(4)}"${kind === 'del' ? '' : ','}`;
  return `${ind}val ${w(1)}${w(2)[0].toUpperCase()}${w(2).slice(1)} = ${w(3)}.${w(4)}(${kind === 'add' ? w(5) : ''})`;
}

/** Every line of a file's diff. Hunks of at most 12 changes with three lines of context around them. */
export function linesOf(f: ReviewFileSpec): DiffLine[] {
  if (f.lines) return f.lines;
  if (f.binary) return [];
  if (f.generated) return generated(f.generated, 0, f.generated);
  const out: DiffLine[] = [];
  let add = f.add,
    del = f.del,
    o = 10 + (hash(f.path) % 200),
    nn = o,
    k = 0;
  while (add > 0 || del > 0) {
    const d = Math.min(del, 6),
      a = Math.min(add, 12 - d || 1);
    out.push({ kind: 'hunk', text: `@@ -${o},${d + 6} +${nn},${a + 6} @@` });
    for (let c = 0; c < 3; c++) out.push({ kind: 'context', old: o++, new: nn++, text: codeLine(f.path, k++, 'context') });
    for (let c = 0; c < d; c++) out.push({ kind: 'del', old: o++, text: codeLine(f.path, k++, 'del') });
    for (let c = 0; c < a; c++) out.push({ kind: 'add', new: nn++, text: codeLine(f.path, k++, 'add') });
    for (let c = 0; c < 3; c++) out.push({ kind: 'context', old: o++, new: nn++, text: codeLine(f.path, k++, 'context') });
    add -= a;
    del -= d;
    o += 30;
    nn += 30;
  }
  return out;
}

/** A generated lockfile's lines, made only for the range asked for. */
export function generated(total: number, from: number, limit: number): DiffLine[] {
  const out: DiffLine[] = [];
  for (let n = from; n < Math.min(total, from + limit); n++) {
    const add = n % 45 !== 0;
    const text = add ? `"@lumen/pkg-${(n * 7919) % 9973}@^${1 + (n % 9)}.${n % 13}.${n % 7}":` : `  version "${n % 5}.${n % 11}.0"`;
    out.push(add ? { kind: 'add', new: n + 1, text } : { kind: 'del', old: n + 1, text });
  }
  return out;
}

export function lineCount(f: ReviewFileSpec): number {
  if (f.generated) return f.generated;
  return linesOf(f).length;
}

export function slice(f: ReviewFileSpec, from: number, limit: number): { lines: DiffLine[]; total: number } {
  if (f.generated) return { lines: generated(f.generated, from, limit), total: f.generated };
  const all = linesOf(f);
  return { lines: all.slice(from, from + limit), total: all.length };
}
