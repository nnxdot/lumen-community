// Round 16, lane ghlinks (Sam: "if agents send paths, if they're on the same device they should link and you can
// click on it"): the file and folder paths an agent writes, read from its words alone. A candidate is only that: it is
// drawn as a link once the engine says it is there (paths.check, one call a message; path-links.svelte.ts). In the
// first script, small: the reply reader splits its words with it.
//
// Forms: Windows' `C:\…` (or `C:/…`) and `\\server\share\…`; a Mac's and Linux's `/…` and `~/…`; relative to the
// thread's folder (`src/app.ts`); each with `:line` or `:line:col` after it. In running words a path ends at a space,
// and needs two names at least (`/Users/dev`, `src/app.ts`) so that "and/or" and "km/s" stay words. Inside code only
// a whole code span, or a whole line of a code block, is one: never half a command line.

/** A path as written, without its line, and where in it. */
export type PathRef = { path: string; line?: number; col?: number };

const NAME = String.raw`[^\s\\/<>"|?*:]+`;
// Absolute: a drive with either slash, a share, a root, a home.
const WIN = String.raw`[A-Za-z]:[\\/](?:${NAME}[\\/])*${NAME}[\\/]?`;
const UNC = String.raw`\\\\${NAME}\\${NAME}(?:\\${NAME})*\\?`;
const UNIX = String.raw`/(?:${NAME}/)+${NAME}/?`;
const HOME = String.raw`~/(?:${NAME}/)*${NAME}/?`;
// Relative: names joined by a slash, the last one with a kind (`.ts`) or ending in a slash.
const REL = String.raw`(?:[\w@.-]+[\\/])+(?:[\w@-][\w@.-]*\.[A-Za-z0-9]{1,10}|[\w@-]+[\\/])`;
const LINE = String.raw`(?::(\d{1,7})(?::(\d{1,5}))?)?`;
const PROSE = new RegExp(`(${WIN}|${UNC}|${UNIX}|${HOME}|${REL})${LINE}`, 'g');
const before = (c: string | undefined) => c === undefined || /[\s(["'`,;]/.test(c);
const after = (c: string | undefined) => c === undefined || /[\s)\]"'`,;.!?]/.test(c);

function ref(path: string, l?: string, c?: string): PathRef {
  return { path, ...(l ? { line: Number(l) } : {}), ...(c ? { col: Number(c) } : {}) };
}
/** Not a path: an address (`https://…`, `www.x/…`), an option (`--a/b`), a number or a date (`1/2`, `2026/12/01`). */
function notPath(p: string): boolean {
  return /:\/\//.test(p) || /^www\./i.test(p) || /^[\d./-]+$/.test(p) || /^-/.test(p);
}

/** Paths in running words: the pieces, plain runs and paths. */
export type PathPiece = { t: 'text'; v: string } | { t: 'path'; v: string; ref: PathRef };
export function pathSplit(v: string): PathPiece[] {
  if (v.indexOf('/') < 0 && v.indexOf('\\') < 0) return [{ t: 'text', v }];
  const out: PathPiece[] = [];
  let from = 0;
  PROSE.lastIndex = 0;
  for (let m: RegExpExecArray | null; (m = PROSE.exec(v)); ) {
    const s = m.index;
    if (!before(v[s - 1]) || notPath(m[1])) {
      PROSE.lastIndex = s + 1;
      continue;
    }
    // A sentence's own stop or bracket after a path is not the path's.
    let path = m[1];
    let raw = m[0];
    if (!m[2]) {
      const cut = path.replace(/[.,;!?)\]]+$/, '');
      if (cut !== path && cut.length > 1) [path, raw] = [cut, cut];
    }
    const e = s + raw.length;
    if (!after(v[e])) continue;
    if (s > from) out.push({ t: 'text', v: v.slice(from, s) });
    out.push({ t: 'path', v: raw, ref: ref(path, m[2], m[3]) });
    from = e;
    PROSE.lastIndex = e;
  }
  if (!out.length) return [{ t: 'text', v }];
  if (from < v.length) out.push({ t: 'text', v: v.slice(from) });
  return out;
}

const WHOLE_ABS = new RegExp(String.raw`^(?:[A-Za-z]:[\\/][^<>"|?*\n]*|\\\\[^\\/\s]+\\[^<>"|?*\n]+|/[^<>"|?*\n:]+|~/[^<>"|?*\n:]*)$`);
const WHOLE_REL = new RegExp(String.raw`^(?:[\w@.-]+[\\/])*[\w@-][\w@.-]*(?:\.[A-Za-z0-9]{1,10}|[\\/])$`);

/** A whole code span, or a whole line of a code block, that is one path (quotes round it allowed): else null.
 *  An absolute path may hold spaces here (`C:\Program Files\…`); a relative one is one name or names joined. */
export function pathAt(code: string): PathRef | null {
  let s = code.trim();
  if (!s || s.length > 1024 || s.includes('\n')) return null;
  if (/^(["'])(.*)\1$/.test(s)) s = s.slice(1, -1).trim();
  const m = /^(.*?)(?::(\d{1,7})(?::(\d{1,5}))?)?$/.exec(s)!;
  let p = m[1];
  // A drive's own colon is the path's (`C:` alone is not a line).
  if (/^[A-Za-z]$/.test(p) && m[2]) return null;
  p = p.replace(/\s+$/, '');
  if (!p || notPath(p)) return null;
  const abs = WHOLE_ABS.test(p);
  if (!abs && !WHOLE_REL.test(p)) return null;
  // A lone name with a kind (`README.md`) is a path; a lone word is not.
  if (!abs && !/[\\/]/.test(p) && !/\.[A-Za-z0-9]{1,10}$/.test(p)) return null;
  // A command is not a path: a relative one has no spaces, and an absolute one no option after a space.
  if (!abs && /\s/.test(p)) return null;
  if (abs && /\s-{1,2}\w/.test(p)) return null;
  return ref(p, m[2], m[3]);
}

/** The key a path is asked and kept by: as written, without its line. */
export const pathKey = (r: PathRef) => r.path;
