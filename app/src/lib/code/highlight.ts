// Code in colour (POLISH.md 3): a small highlighter of its own, never in the first script (code/syn.svelte.ts loads
// it the first time code is shown). It reads one line at a time, so a windowed diff colours only the lines it draws,
// and a code block carries what is still open at a line's end (a block comment, a multi-line string) to the next.
// It is not a parser: it tells comments, strings, numbers, keywords, calls and types apart by their shape, which is
// what the six colours say. The colours are the kit's tokens (UI-RULES.md section 2), held at 4.5:1 on white and on
// the added and removed lines' grounds.
//
// Languages: TypeScript and JavaScript (with JSX and Svelte's script), Rust, Python, Kotlin, Swift, Go, Java, C, C++,
// C#, Ruby, PHP, shell (sh, bash, zsh, a console), JSON, YAML, TOML, CSS (and SCSS), HTML, XML and SVG, SQL. Anything
// else is drawn plain.

import { TextCache } from '../text-cache';

/** What a piece of a line is: a keyword, a string, a number, a call, a type, a comment, or plain text (''). */
export type TokKind = '' | 'kw' | 'str' | 'num' | 'call' | 'type' | 'com';
export interface Tok {
  k: TokKind;
  v: string;
}
/** What a line leaves open for the next: nothing, a block comment, or a string that runs on (its closing quote). */
export type Open = null | { com: string } | { str: string };

interface Lang {
  kw: Set<string>;
  types?: Set<string>;
  /** Line comments. */
  line: string[];
  /** Block comments: opening and closing. */
  block?: [string, string];
  /** Quotes; a long quote (```, """ or a backtick) may run on past the line's end. */
  quotes: string[];
  long?: string[];
  /** Capitalised words are types (in most languages they are; not in SQL or shell). */
  caps: boolean;
  /** The first word on a line is a command (shell). */
  cmd?: boolean;
  /** Words may hold "-" (CSS, shell, HTML attributes). */
  dash?: boolean;
  /** Markup: <tag and </tag are keywords, attribute names plain. */
  tags?: boolean;
}

const set = (s: string) => new Set(s.split(' '));
const C_TYPES = 'int long short char float double void bool boolean byte unsigned signed size_t string';
const JS: Lang = {
  kw: set('abstract as async await break case catch class const continue debugger declare default delete do else enum export extends false finally for from function get if implements import in instanceof interface is keyof let new null of override private protected public readonly return satisfies set static super switch this throw true try type typeof undefined var void while with yield'),
  types: set('string number boolean any unknown never object symbol bigint'),
  line: ['//'],
  block: ['/*', '*/'],
  quotes: ['"', "'", '`'],
  long: ['`'],
  caps: true,
};
const LANGS: Record<string, Lang> = {
  js: JS,
  rust: {
    kw: set('as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while'),
    types: set('i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 bool char str'),
    line: ['//'],
    block: ['/*', '*/'],
    quotes: ['"'],
    caps: true,
  },
  py: {
    kw: set('and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return self True try while with yield match case'),
    types: set('int float str bytes bool list dict set tuple object'),
    line: ['#'],
    quotes: ['"""', "'''", '"', "'"],
    long: ['"""', "'''"],
    caps: true,
  },
  kotlin: {
    kw: set('as break by class companion const continue data do else enum false for fun if import in interface internal is lateinit null object open operator out override package private protected public return sealed super suspend this throw true try typealias val var when while'),
    line: ['//'],
    block: ['/*', '*/'],
    quotes: ['"""', '"', "'"],
    long: ['"""'],
    caps: true,
  },
  swift: {
    kw: set('as associatedtype break case catch class continue default defer do else enum extension false fileprivate for func guard if import in init inout internal is let nil open operator private protocol public repeat rethrows return self Self static struct subscript super switch throw throws true try typealias var where while async await some any'),
    line: ['//'],
    block: ['/*', '*/'],
    quotes: ['"""', '"'],
    long: ['"""'],
    caps: true,
  },
  go: {
    kw: set('break case chan const continue default defer else fallthrough false for func go goto if import interface iota map nil package range return select struct switch true type var'),
    types: set('bool byte complex64 complex128 error float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 uintptr any'),
    line: ['//'],
    block: ['/*', '*/'],
    quotes: ['"', "'", '`'],
    long: ['`'],
    caps: true,
  },
  c: {
    kw: set('abstract auto break case catch class const constexpr continue default delete do else enum explicit extern false final finally for friend goto if import inline namespace new null nullptr operator override package private protected public register return sealed sizeof static struct super switch template this throw throws true try typedef typename union using var virtual volatile while #include #define #ifdef #ifndef #endif #if #else #pragma'),
    types: set(C_TYPES),
    line: ['//'],
    block: ['/*', '*/'],
    quotes: ['"', "'"],
    caps: true,
  },
  ruby: {
    kw: set('alias and begin break case class def defined? do else elsif end ensure false for if in module next nil not or redo require rescue retry return self super then true undef unless until when while yield attr_reader attr_accessor'),
    line: ['#'],
    quotes: ['"', "'"],
    caps: true,
  },
  php: {
    kw: set('abstract and array as break case catch class clone const continue declare default do echo else elseif empty extends false final finally fn for foreach function global if implements include interface isset list namespace new null or print private protected public require return static switch this throw trait true try unset use var while yield'),
    line: ['//', '#'],
    block: ['/*', '*/'],
    quotes: ['"', "'"],
    caps: true,
  },
  sh: {
    kw: set('if then else elif fi for while until do done case esac in function select return exit export local readonly declare unset set shift break continue source alias time'),
    line: ['#'],
    quotes: ['"', "'"],
    caps: false,
    cmd: true,
    dash: true,
  },
  json: { kw: set('true false null'), line: [], quotes: ['"'], caps: false },
  yaml: { kw: set('true false null yes no on off'), line: ['#'], quotes: ['"', "'"], caps: false, dash: true },
  toml: { kw: set('true false'), line: ['#'], quotes: ['"""', "'''", '"', "'"], long: ['"""', "'''"], caps: false, dash: true },
  css: {
    kw: set('@media @import @keyframes @font-face @supports @layer @theme @apply @use @include @mixin !important from to and not only'),
    line: [],
    block: ['/*', '*/'],
    quotes: ['"', "'"],
    caps: false,
    dash: true,
  },
  html: { kw: new Set(), line: [], block: ['<!--', '-->'], quotes: ['"', "'"], caps: false, dash: true, tags: true },
  sql: {
    kw: set('select from where and or not insert into values update set delete create table index view drop alter add column primary key foreign references join left right inner outer full on as group by order having limit offset distinct union all null is in like between case when then else end begin commit rollback with returning default unique check exists integer text real blob varchar boolean'),
    line: ['--'],
    block: ['/*', '*/'],
    quotes: ["'", '"'],
    caps: false,
  },
};
LANGS.java = { ...LANGS.c, kw: set('abstract assert break case catch class const continue default do else enum extends false final finally for goto if implements import instanceof interface native new null package private protected public return static strictfp super switch synchronized this throw throws transient true try var void volatile while record yield'), types: set('int long short char float double boolean byte void') };
LANGS.cs = { ...LANGS.c, kw: set('abstract as async await base break case catch checked class const continue default delegate do else enum event explicit extern false finally fixed for foreach goto if implicit in interface internal is lock namespace new null object operator out override params private protected public readonly record ref return sealed sizeof static struct switch this throw true try typeof using var virtual void volatile while yield get set init'), types: set('int long short char float double decimal bool byte string object void') };

const ALIAS: Record<string, string> = {
  ts: 'js', tsx: 'js', jsx: 'js', mjs: 'js', cjs: 'js', mts: 'js', cts: 'js', javascript: 'js', typescript: 'js', svelte: 'js', vue: 'js',
  rs: 'rust', python: 'py', pyi: 'py', kt: 'kotlin', kts: 'kotlin', golang: 'go', h: 'c', cc: 'c', cpp: 'c', cxx: 'c', hpp: 'c', hh: 'c', 'c++': 'c', m: 'c', mm: 'c',
  csharp: 'cs', 'c#': 'cs', rb: 'ruby', bash: 'sh', zsh: 'sh', shell: 'sh', console: 'sh', shellsession: 'sh', fish: 'sh', ps1: 'sh', powershell: 'sh',
  jsonc: 'json', json5: 'json', yml: 'yaml', scss: 'css', less: 'css', sass: 'css', htm: 'html', xml: 'html', svg: 'html', plist: 'html', xhtml: 'html',
  sqlite: 'sql', psql: 'sql', mysql: 'sql', gradle: 'kotlin', groovy: 'kotlin', dart: 'js', scala: 'kotlin',
};
const NAMES: Record<string, string> = { Dockerfile: 'sh', Makefile: 'sh', makefile: 'sh', Justfile: 'sh', Gemfile: 'ruby', Rakefile: 'ruby', 'Cargo.lock': 'toml', '.bashrc': 'sh', '.zshrc': 'sh', '.env': 'sh' };

/** The language of a fence's word ("ts", "rust", "bash") or of a file's path, or null for one it does not know. */
export function langOf(nameOrPath: string | undefined): string | null {
  if (!nameOrPath) return null;
  const w = nameOrPath.trim();
  const base = w.split(/[\\/]/).pop() ?? w;
  if (Object.hasOwn(NAMES, base)) return NAMES[base];
  const dot = base.lastIndexOf('.');
  const ext = (dot >= 0 ? base.slice(dot + 1) : base).toLowerCase();
  if (Object.hasOwn(LANGS, ext)) return ext;
  return Object.hasOwn(ALIAS, ext) ? ALIAS[ext] : null;
}

const isIdStartCode = (cc: number) =>
  (cc >= 65 && cc <= 90) || (cc >= 97 && cc <= 122) || cc === 95 || cc === 36 || cc === 64 || cc === 35 || cc >= 0xc0;
const isIdCode = (cc: number, dash: boolean) =>
  (cc >= 65 && cc <= 90) || (cc >= 97 && cc <= 122) || (cc >= 48 && cc <= 57) || cc === 95 || cc === 36 || cc === 63 || cc === 33 || (dash && cc === 45) || cc >= 0xc0;
const isDigit = (cc: number) => cc >= 48 && cc <= 57;
const isHex = (cc: number) => (cc >= 48 && cc <= 57) || (cc >= 65 && cc <= 70) || (cc >= 97 && cc <= 102);
const NUM_Y = /(?:0[xX][0-9a-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|(?:\d[\d_]*(?:\.\d[\d_]*)?|\.\d+)(?:[eE][+-]?\d+)?)[a-zA-Z%]*/y;
const HEX_Y = /#[0-9a-fA-F]{3,8}\b/y;
const TAG_Y = /<\/?[A-Za-z][\w:.-]*|<[!?][\w-]*/y;

function isCamelType(w: string): boolean {
  const n = w.length;
  if (n < 2) return false;
  const c0 = w.charCodeAt(0);
  if (c0 < 65 || c0 > 90) return false;
  let hasLower = false;
  for (let k = 1; k < n; k++) {
    const cc = w.charCodeAt(k);
    if (cc >= 97 && cc <= 122) hasLower = true;
    else if (!((cc >= 65 && cc <= 90) || (cc >= 48 && cc <= 57) || cc === 95)) return false;
  }
  return hasLower;
}

/** One line as coloured pieces, and what it leaves open. `open` is what the line before left open (code blocks);
 *  a diff line passes nothing. Joined, the pieces are the line exactly. */
export function tokens(line: string, lang: string | null, open: Open = null): { toks: Tok[]; open: Open } {
  const L = lang && Object.hasOwn(LANGS, lang) ? LANGS[lang] : undefined;
  if (!L || !line) return { toks: line ? [{ k: '', v: line }] : [], open: L ? open : null };
  const out: Tok[] = [];
  let plainFrom = -1;
  const flushPlain = (end: number) => {
    if (plainFrom < 0) return;
    const v = line.slice(plainFrom, end);
    plainFrom = -1;
    const last = out[out.length - 1];
    if (last && last.k === '') last.v += v;
    else out.push({ k: '', v });
  };
  const push = (k: TokKind, v: string) => {
    if (!v) return;
    const last = out[out.length - 1];
    if (last && last.k === k) last.v += v;
    else out.push({ k, v });
  };
  let i = 0;
  const n = line.length;
  // What the line before left open.
  if (open && 'com' in open) {
    const e = line.indexOf(open.com);
    if (e < 0) return { toks: [{ k: 'com', v: line }], open };
    push('com', line.slice(0, e + open.com.length));
    i = e + open.com.length;
    open = null;
  } else if (open && 'str' in open) {
    const e = closeAt(line, 0, open.str);
    if (e < 0) return { toks: [{ k: 'str', v: line }], open };
    push('str', line.slice(0, e));
    i = e;
    open = null;
  }
  const dash = !!L.dash;
  const isSh = L === LANGS.sh;
  const isCss = L === LANGS.css;
  const isRust = L === LANGS.rust;
  const lineComments = L.line;
  const lineCommentsLen = lineComments.length;
  const block = L.block;
  const block0 = block ? block[0].charCodeAt(0) : -1;
  const quotes = L.quotes;
  const quotesLen = quotes.length;
  const tags = !!L.tags;
  let lineStart = true;
  let sawTag = false;
  while (i < n) {
    const cc = line.charCodeAt(i);
    // Space keeps "the first word" of a shell line ahead.
    if (cc === 32 || cc === 9) {
      if (plainFrom < 0) plainFrom = i;
      i++;
      while (i < n) {
        const c2 = line.charCodeAt(i);
        if (c2 !== 32 && c2 !== 9) break;
        i++;
      }
      continue;
    }
    // Comments.
    if (lineCommentsLen > 0) {
      let lc = false;
      for (let k = 0; k < lineCommentsLen; k++) {
        const p = lineComments[k];
        if (cc === p.charCodeAt(0) && (p.length === 1 || line.startsWith(p, i))) {
          if (p === '#' && isSh && i > 0) {
            const pc = line.charCodeAt(i - 1);
            if (pc !== 32 && pc !== 9 && pc !== 10 && pc !== 13 && pc !== 12 && pc !== 11 && !/\s/.test(line[i - 1])) continue;
          }
          lc = true;
          break;
        }
      }
      if (lc) {
        flushPlain(i);
        push('com', line.slice(i));
        return { toks: out, open: null };
      }
    }
    if (cc === block0 && block && line.startsWith(block[0], i)) {
      flushPlain(i);
      const e = line.indexOf(block[1], i + block[0].length);
      if (e < 0) {
        push('com', line.slice(i));
        return { toks: out, open: { com: block[1] } };
      }
      push('com', line.slice(i, e + block[1].length));
      i = e + block[1].length;
      lineStart = false;
      continue;
    }
    // Strings (in markup, only inside a tag: the text between tags is plain).
    if ((cc === 34 || cc === 39 || cc === 96) && (!tags || sawTag)) {
      let q: string | null = null;
      for (let k = 0; k < quotesLen; k++) {
        const p = quotes[k];
        if (cc === p.charCodeAt(0) && (p.length === 1 || line.startsWith(p, i))) {
          q = p;
          break;
        }
      }
      if (q) {
        flushPlain(i);
        const e = closeAt(line, i + q.length, q);
        if (e < 0) {
          push('str', line.slice(i));
          return { toks: out, open: L.long?.includes(q) ? { str: q } : null };
        }
        push('str', line.slice(i, e));
        i = e;
        lineStart = false;
        continue;
      }
    }
    // Markup: <tag, </tag, /> and > are keywords.
    if (tags) {
      if (cc === 60) {
        TAG_Y.lastIndex = i;
        const m = TAG_Y.exec(line);
        if (m) {
          flushPlain(i);
          push('kw', m[0]);
          i += m[0].length;
          sawTag = true;
          continue;
        }
      } else if (cc === 62 || (cc === 47 && i + 1 < n && line.charCodeAt(i + 1) === 62)) {
        flushPlain(i);
        const v = cc === 62 ? '>' : '/>';
        push('kw', v);
        i += v.length;
        sawTag = false;
        continue;
      }
    }
    // Numbers, and a CSS colour.
    if (
      isDigit(cc) ||
      (cc === 46 && i + 1 < n && isDigit(line.charCodeAt(i + 1))) ||
      (isCss && cc === 35 && i + 3 < n && isHex(line.charCodeAt(i + 1)) && isHex(line.charCodeAt(i + 2)) && isHex(line.charCodeAt(i + 3)))
    ) {
      if (i === 0 || !isIdCode(line.charCodeAt(i - 1), dash)) {
        const re = cc === 35 ? HEX_Y : NUM_Y;
        re.lastIndex = i;
        const m = re.exec(line);
        if (m) {
          flushPlain(i);
          push('num', m[0]);
          i += m[0].length;
          lineStart = false;
          continue;
        }
      }
    }
    // Words.
    if (isIdStartCode(cc) || (dash && cc === 45 && i + 1 < n && isIdStartCode(line.charCodeAt(i + 1)))) {
      let j = i + 1;
      while (j < n && isIdCode(line.charCodeAt(j), dash)) j++;
      const w = line.slice(i, j);
      let k: TokKind = '';
      const next = j < n ? line.charCodeAt(j) : -1;
      if (L.kw.has(w) || (!L.caps && !L.cmd && L.kw.has(w.toLowerCase()))) k = 'kw';
      else if (L.cmd && lineStart && cc !== 36 && next !== 61) k = 'call';
      else if (L.cmd && cc === 36) k = 'type';
      else if (L.types?.has(w)) k = 'type';
      else if (next === 40 || (isRust && next === 33 && j + 1 < n && line.charCodeAt(j + 1) === 40)) k = 'call';
      else if (L.caps && isCamelType(w)) k = 'type';
      else if (isCss && next === 58 && !lineStart) k = '';
      if (k) {
        flushPlain(i);
        push(k, w);
      } else if (plainFrom < 0) {
        plainFrom = i;
      }
      i = j;
      lineStart = false;
      continue;
    }
    // A shell's prompt or a pipe starts a command again.
    if (L.cmd && (cc === 124 || cc === 59 || cc === 38 || (cc === 36 && lineStart && i + 1 < n && line.charCodeAt(i + 1) === 32))) {
      if (plainFrom < 0) plainFrom = i;
      i++;
      lineStart = true;
      continue;
    }
    if (plainFrom < 0) plainFrom = i;
    i++;
    if (cc !== 40 && cc !== 41) lineStart = false;
  }
  flushPlain(n);
  return { toks: out, open: null };
}

/** Where a string that began before `from` ends (just past its quote), or -1 when it runs past the line. */
function closeAt(line: string, from: number, q: string): number {
  if (q.length > 1) {
    const e = line.indexOf(q, from);
    return e < 0 ? -1 : e + q.length;
  }
  const qc = q.charCodeAt(0);
  const n = line.length;
  for (let i = from; i < n; i++) {
    const cc = line.charCodeAt(i);
    if (cc === 92) {
      i++;
      continue;
    }
    if (cc === qc) return i + 1;
  }
  return -1;
}

// Lines already read, by language, open state and text: a windowed diff draws the same lines again as it scrolls, and a
// streaming code block reads its earlier lines again with each batch. Kept small.
const cache = new TextCache<{ toks: Tok[]; open: Open }>(4000, 2 * 1024 * 1024);
function cachedLine(line: string, lang: string, open: Open): { toks: Tok[]; open: Open } {
  const openKey = open ? ('com' in open ? 'c' + open.com : 's' + open.str) : '';
  const key = lang + '\u0000' + openKey + '\u0000' + line;
  let r = cache.get(key);
  if (!r) {
    r = tokens(line, lang, open);
    cache.set(key, r, key.length * 2 + r.toks.length * 64);
  }
  return r;
}
/** One line of a diff (or anything read a line at a time): its pieces, read once. */
export function lineTokens(line: string, lang: string | null): Tok[] {
  if (!lang || !Object.hasOwn(LANGS, lang)) return line ? [{ k: '', v: line }] : [];
  if (!line) return [];
  return cachedLine(line, lang, null).toks;
}
// Large one-off files would evict thousands of small diff lines. Keep only the last
// large block's contiguous prefix, reusing it while a reply streams or redraws.
// A change ends reuse even if later lines match, since their opening state may differ.
type Prefix = { lang: string; lines: string[]; rows: Tok[][]; states: Open[] };
let prefix: Prefix | undefined;

/** A code block's text as lines of pieces, what each line leaves open carried to the next. Very long blocks are
 *  coloured to 2,000 lines; the rest is drawn plain. */
export function blockTokens(text: string, lang: string | null): Tok[][] {
  const lines = text.split('\n');
  const out: Tok[][] = new Array(lines.length);
  const known = lang !== null && Object.hasOwn(LANGS, lang);
  if (!known) {
    for (let i = 0; i < lines.length; i++) {
      const l = lines[i];
      out[i] = l ? [{ k: '', v: l }] : [];
    }
    return out;
  }
  const large = lines.length >= 128;
  const prev = large && prefix?.lang === lang ? prefix : undefined;
  const states: Open[] = [];
  let weight = 0;
  let open: Open = null;
  let i = 0;
  if (prev) {
    for (; i < prev.states.length && i < lines.length && lines[i] === prev.lines[i]; i++) {
      out[i] = prev.rows[i];
      open = states[i] = prev.states[i];
      weight += lines[i].length * 2 + out[i].length * 64;
    }
  }
  for (; i < lines.length; i++) {
    const l = lines[i];
    if (i >= 2000 || l.length > 2000) {
      out[i] = l ? [{ k: '', v: l }] : [];
      continue;
    }
    if (!l) out[i] = [];
    else {
      const r = large ? tokens(l, lang, open) : cachedLine(l, lang, open);
      out[i] = r.toks;
      open = r.open;
    }
    if (large && states.length === i) {
      weight += l.length * 2 + out[i].length * 64;
      if (weight <= 2 * 1024 * 1024) states.push(open);
    }
  }
  if (large) prefix = { lang, states, lines: lines.slice(0, states.length), rows: out.slice(0, states.length) };
  return out;
}
