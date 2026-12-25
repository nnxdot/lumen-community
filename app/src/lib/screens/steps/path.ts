// Round 26 (item 13, Sam: "Theres no way to read these paths"): a step's path shows its end, not its start: its first
// folder, then the folders nearest the file (the middle gives way first, "…"), then the file's name whole. Its row
// opens to it in full, with a copy key. Windows paths too (her picture: C:\Users\Koi\AppData\Roaming\Lumen…).
import type { Step } from '../../protocol/types';
import type { StepLine } from './stepline';

export interface PathParts {
  /** The root and its first folder ("C:\", "/Users/", "~/", "src/"), kept. */
  head: string;
  /** The folders after it, which give way from their start. */
  mid: string;
  /** The file's name, kept whole while it fits. */
  base: string;
}

/** A path cut into the part kept at its start, the middle that gives way, and the file's name. Null: not a path. */
export function pathParts(p: string): PathParts | null {
  const last = Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\'));
  if (last < 0 || last === p.length - 1) return null;
  const base = p.slice(last + 1);
  const dir = p.slice(0, last + 1);
  // The root ("/", "C:\", "\\server\") and its first folder.
  const m = /^(\\\\[^\\/]+[\\/]|[A-Za-z]:[\\/]|~[\\/]|[\\/])?[^\\/]*[\\/]/.exec(dir);
  const head = m ? m[0] : '';
  return { head, mid: dir.slice(head.length), base };
}

/** What a step's row can open to in full: its path, command, query or address, each on its own line. */
export interface Whole {
  /** The text the row shows, cut where it must. */
  text: string;
  /** In full, one item a line (a group of reads: each file's whole path). */
  lines: string[];
  mono: boolean;
  /** A path, drawn with its end kept. */
  path: PathParts | null;
  /** Always a key (a path, or reads whose folders the row leaves out); else only once it is cut. */
  always: boolean;
}

const PATHS = new Set<Step['kind']>(['read', 'edit', 'write']);

export function wholeOf(s: Step, w: StepLine): Whole | null {
  const obj = w.obj?.trim();
  if (!obj) return null;
  const path = PATHS.has(s.kind) && obj === s.path?.trim() ? pathParts(obj) : null;
  return { text: obj, lines: [obj], mono: w.mono, path, always: !!path };
}

/** A row of reads one after another ("Read 3 files a.ts, b.ts, c.ts"): opened, each file's whole path. */
export function readsWhole(reads: readonly Step[]): Whole {
  const paths = reads.map((x) => x.path ?? '').filter(Boolean);
  const base = (p: string) => p.slice(Math.max(p.lastIndexOf('/'), p.lastIndexOf('\\')) + 1);
  return { text: paths.map(base).join(', '), lines: paths, mono: true, path: null, always: true };
}
