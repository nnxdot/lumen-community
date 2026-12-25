// The reader of agents' replies (round 17, lane markdown: "add all markdown support"). Markdown is read by markdown-it
// (CommonMark, with GitHub's tables, strikethrough, autolinks, task lists and footnotes), and its tokens are put into
// Lumen's own tree of plain objects, drawn by Svelte as elements (Markdown.svelte): no HTML string is ever built or
// drawn, so nothing an agent writes can become markup. The few tags GitHub draws are read as Lumen's own pieces
// (`details` and `summary` fold, `kbd`, `sub`, `sup`, `br`); every other tag shows as its text, comments as nothing.
// Lumen's own on top: math ($…$, $$…$$, \[…\], math fences), GitHub's NOTE / TIP / IMPORTANT / WARNING / CAUTION
// alerts, visuals an agent wrote as inline code, the paths an agent names (round 16) and GitHub's short forms
// (`#123`, `owner/repo#1`). A picture's address and a code fence's language are only data here: what is drawn for
// them (and that nothing of them runs or reaches the network) is the renderer's (Markdown.svelte, media/).
//
// Made for streaming: a reply is read from the start of its last top-level block only (the blocks before it are
// closed, kept as the same objects and never read again), and a very long paragraph still being written is cut into
// pieces (LONG) so each event reads one piece. Read whole (a finished reply), it gives the same blocks, the footnotes
// moved to the foot and every reference link found.

import { TextCache } from '../text-cache';
import { steady } from './steady';
import MarkdownIt from 'markdown-it';
import footnote from 'markdown-it-footnote';
import type Token from 'markdown-it/lib/token.mjs';
import type StateInline from 'markdown-it/lib/rules_inline/state_inline.mjs';
import type StateBlock from 'markdown-it/lib/rules_block/state_block.mjs';
import { ghSplit } from '../screens/git/gh-ref';
import { pathAt, pathSplit, type PathRef } from '../screens/files/path-ref';

export type Inline =
  | { t: 'text'; v: string }
  /** `raw`: the span as written when it held line ends (CommonMark makes them spaces), read for an inline visual. */
  | { t: 'code'; v: string; raw?: string }
  | { t: 'strong'; c: Inline[] }
  | { t: 'em'; c: Inline[] }
  /** Round 16 (ghlinks): `num` is a short `#123`, the repository's where it is drawn (href empty); plain with none. */
  /** `to`: round 17, its words name another host than it goes to (`github.com/x` to `evil.example`): that host. */
  | { t: 'link'; href: string; c: Inline[]; num?: number; title?: string; to?: string }
  /** Round 16 (ghlinks): a path an agent wrote (in running words, or a whole code span: `code`), a link once the
   *  engine says it is there (Markdown.svelte). */
  | { t: 'path'; v: string; ref: PathRef; code?: true; href?: string; title?: string; w?: Inline[] }
  | { t: 'del'; c: Inline[] }
  /** Round 17: a link whose target is neither the web, mail nor a path (`#a-heading`, another scheme): its words, the
   *  target said when pointed at, never followed. */
  | { t: 'tip'; c: Inline[]; tip: string; title?: string }
  /** Round 17: `<kbd>`, `<sub>`, `<sup>`. A footnote's mark is a `sup` with its number, `fn`, and which mark of that
   *  note it is, `sub` (each goes to its note, and the note back to it). */
  | { t: 'kbd' | 'sub' | 'sup'; c: Inline[]; fn?: number; sub?: number }
  /** A picture inside running text: drawn as a small one (pictures alone in a paragraph are a block, `pics`). */
  | { t: 'img'; src: string; alt: string; title?: string }
  /** $…$ that looks like math (it has \, ^ or _), or $$…$$ inside a paragraph (`display`). */
  | { t: 'math'; v: string; display?: true }
  | { t: 'br' };

/** A list's item: its first paragraph's words, its task box (`[ ]` false, `[x]` true), a list right under it (`sub`),
 *  and whatever else it holds (`more`: code, tables, more paragraphs, quotes). `vis`: visuals it wrote as inline code. */
export type Item = { c: Inline[]; check?: boolean; sub?: List; vis?: Vis[]; more?: Block[] };
/** Round 17, lane visuals: a visual an agent wrote as inline code where a fenced block belongs, read as that block. */
export type Vis = { lang: string; v: string };
/** `loose`: its items are paragraphs, spaced as paragraphs (a blank line between items, as CommonMark reads it). */
export type List = { ordered: boolean; start: number; items: Item[]; loose?: true };
export type Callout = 'note' | 'tip' | 'important' | 'warning' | 'caution';
export type Align = '' | 'l' | 'c' | 'r';
export type Note = { n: number; label: string; c: Inline[]; blocks?: Block[]; backs?: number };

export type Block =
  /** cut: a long paragraph cut here while it streamed, and continued in the next block, marked cont: drawn with no
   *  space between them, so the pieces read as one paragraph. */
  | { id: number; t: 'p'; c: Inline[]; cut?: true; cont?: true; vis?: Vis[] }
  | { id: number; t: 'h'; level: number; c: Inline[] }
  | { id: number; t: 'ul' | 'ol'; start: number; items: Item[]; loose?: true }
  /** blocks: a quote (or an alert) holding more than one paragraph, read as blocks. */
  | { id: number; t: 'quote'; c: Inline[]; call?: Callout; blocks?: Block[] }
  /** Footnotes. Read whole, at the foot (`foot`), each with its way back to its marks; while a reply streams, a
   *  note's text is drawn small where it is written, and moves to the foot once the reply ends. */
  | { id: number; t: 'fn'; notes: Note[]; foot?: true }
  | { id: number; t: 'code'; lang: string; v: string }
  | { id: number; t: 'table'; align: Align[]; head: Inline[][]; rows: Inline[][][] }
  /** A paragraph that is only pictures. */
  | { id: number; t: 'pics'; items: { src: string; alt: string; title?: string }[] }
  /** Display math: $$…$$, \[…\], or a math, latex, tex or katex fence. */
  | { id: number; t: 'math'; v: string }
  /** Round 17: `<details>`, folded (or `open`), its `<summary>` as the line that opens it. */
  | { id: number; t: 'details'; open: boolean; sum: Inline[] | null; blocks: Block[] }
  /** Round 17: a block of HTML that isn't one of GitHub's few drawn tags: shown as its text, never as markup. */
  | { id: number; t: 'html'; v: string }
  | { id: number; t: 'hr' };

/** A `<details>`'s tags while blocks are read: folded into a `details` block (fold) once the blocks around are known. */
type Mark = { id: number; t: 'dmark'; m: 'open' | 'close' | 'sum'; open?: boolean; c?: Inline[] };
type Out = Block | Mark;

// Round 17, lane visuals (Sam's picture 29): an agent that writes a visual as inline code, `lumen-visual {…}` (or
// ```lumen-visual … ``` on the line of its label, which Markdown reads as inline code too), meant a block. Inline code
// that is a whole visual becomes that block, drawn after the words it sat in: JSON that parses whole as an object with
// a `type`, or `mermaid` and a diagram's kind. Only read, never run; anything else stays code.
const INLINE_VIS = /^(lumen-visual|lumen-chart|visual)\s+(\{[\s\S]*\})$/i;
const INLINE_MERMAID = /^mermaid\s+((?:flowchart|graph|sequenceDiagram|classDiagram|stateDiagram(?:-v2)?|erDiagram|gantt|pie|mindmap|timeline)\b[\s\S]*)$/;
export function inlineVisual(code: string): Vis | null {
  const t = code.trim();
  if (t.length > 400000) return null;
  const m = INLINE_VIS.exec(t);
  if (m) {
    try {
      const j: unknown = JSON.parse(m[2]);
      if (j && typeof j === 'object' && !Array.isArray(j) && typeof (j as { type?: unknown }).type === 'string') return { lang: m[1].toLowerCase(), v: m[2] };
    } catch {
      /* not a whole visual: it stays code */
    }
    return null;
  }
  const d = INLINE_MERMAID.exec(t);
  // On one line, Mermaid's own `;` ends a statement.
  return d ? { lang: 'mermaid', v: d[1].includes('\n') ? d[1] : d[1].split(/\s*;\s*/).filter(Boolean).join('\n') } : null;
}
/** The words with each inline visual taken out, and the visuals. */
function lift(c: Inline[]): { c: Inline[]; vis?: Vis[] } {
  if (!c.some((x) => x.t === 'code')) return { c };
  const vis: Vis[] = [];
  const out = c.filter((x) => {
    const r = x.t === 'code' ? inlineVisual(x.raw ?? x.v) : null;
    if (r) vis.push(r);
    return !r;
  });
  return vis.length ? { c: out, vis } : { c };
}

/** Appends text with GitHub's short forms and the paths an agent names as links (round 16); never inside a link's words. */
function pushText(dst: Inline[], v: string, plain: boolean): void {
  if (plain) {
    dst.push({ t: 'text', v });
    return;
  }
  const hasGh = v.indexOf('#') >= 0 || v.indexOf('@') >= 0;
  const hasPath = v.indexOf('/') >= 0 || v.indexOf('\\') >= 0;
  if (!hasGh && !hasPath) {
    dst.push({ t: 'text', v });
    return;
  }
  if (!hasGh) {
    const ps = pathSplit(v);
    for (let i = 0; i < ps.length; i++) {
      const y = ps[i];
      dst.push(y.t === 'text' ? y : { t: 'path', v: y.v, ref: y.ref });
    }
    return;
  }
  const gs = ghSplit(v);
  for (let i = 0; i < gs.length; i++) {
    const x = gs[i];
    if (x.t === 'text') {
      if (hasPath) {
        const ps = pathSplit(x.v);
        for (let j = 0; j < ps.length; j++) {
          const y = ps[j];
          dst.push(y.t === 'text' ? y : { t: 'path', v: y.v, ref: y.ref });
        }
      } else {
        dst.push(x);
      }
    } else if (x.t === 'link') {
      dst.push({ t: 'link', href: x.href, c: [{ t: 'text', v: x.v }] });
    } else {
      dst.push({ t: 'link', href: '', num: x.n, c: [{ t: 'text', v: x.v }] });
    }
  }
}

// HTML entities, as GitHub reads them: named ones agents write, and any by its number (markdown-it reads every one
// of HTML's names in a reply; this is for callers that hold text outside Markdown).
const NAMED: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: '\u00a0', copy: '©', reg: '®', trade: '™', hellip: '…', mdash: '—', ndash: '–', laquo: '«', raquo: '»', middot: '·', times: '×', divide: '÷', deg: '°', plusmn: '±', larr: '←', rarr: '→', uarr: '↑', darr: '↓', harr: '↔', check: '✓', bull: '•', para: '¶', sect: '§', euro: '€', pound: '£', yen: '¥', cent: '¢', ldquo: '“', rdquo: '”', lsquo: '‘', rsquo: '’', zwj: '\u200d', ensp: '\u2002', emsp: '\u2003', thinsp: '\u2009' };
export function entities(v: string): string {
  return v.replace(/&(#\d{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z][A-Za-z0-9]{1,31});/g, (m, e: string) => {
    if (e[0] !== '#') return NAMED[e] ?? m;
    const n = e[1] === 'x' || e[1] === 'X' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
    return n > 0 && n <= 0x10ffff && !(n >= 0xd800 && n <= 0xdfff) ? String.fromCodePoint(n) : '\ufffd';
  });
}

/** Round 17: a link's target as a path: a `file:` address made a path (`file:///C:/x` is `C:/x`), and a PC's `C:~/…`,
 *  which an agent wrote for the home folder, as `~/…`. */
export function linkPath(href: string): string {
  let p = href;
  if (/^file:/i.test(p)) {
    p = p.replace(/^file:(\/\/(localhost)?)?/i, '');
    try {
      p = decodeURIComponent(p);
    } catch {
      /* kept as written */
    }
    if (/^\/[A-Za-z]:/.test(p)) p = p.slice(1);
  }
  return p.replace(/^[A-Za-z]:(?=~[\\/])/, '').replace(/^~\\/, '~/');
}

/** Math at src[i] (a `$`): $$…$$ anywhere, or $…$ only when it looks like math, so "$5 and $10" stays words: no
 *  space just inside either `$`, no letter or digit just outside them, on one line, at most 120 characters, and with a
 *  \, ^ or _ in it (the current Lumen's rule, Markdown.kt `inlineMath`). */
function mathAt(src: string, i: number, max: number): { v: string; display: boolean; end: number } | null {
  if (src[i + 1] === '$') {
    const end = src.indexOf('$$', i + 2);
    if (end < 0 || end + 2 > max || end - i > 4000) return null;
    const v = src.slice(i + 2, end).trim();
    if (!v || /\n\s*\n/.test(v)) return null;
    return { v, display: true, end: end + 2 };
  }
  const before = src[i - 1] ?? ' ';
  if (/[\p{L}\p{N}$]/u.test(before) || src[i + 1] === ' ' || src[i + 1] === undefined) return null;
  let j = i + 1;
  while (j < max && src[j] !== '$' && src[j] !== '\n' && j - i <= 120) j++;
  if (j >= max || src[j] !== '$' || src[j - 1] === ' ' || /[\p{L}\p{N}$]/u.test(src[j + 1] ?? ' ')) return null;
  const v = src.slice(i + 1, j);
  if (!/[\\^_]/.test(v)) return null;
  return { v, display: false, end: j + 1 };
}
function mathInline(state: StateInline, silent: boolean): boolean {
  if (state.src.charCodeAt(state.pos) !== 0x24) return false;
  const m = mathAt(state.src, state.pos, state.posMax);
  if (!m) return false;
  if (!silent) {
    const t = state.push('math_inline', '', 0);
    t.content = m.v;
    t.meta = { display: m.display };
  }
  state.pos = m.end;
  return true;
}
/** A block of display math: $$…$$ or \[…\], alone on its lines (one line or several, no blank line inside). */
function mathBlock(state: StateBlock, start: number, end: number, silent: boolean): boolean {
  if (state.sCount[start] - state.blkIndent >= 4) return false;
  const pos = state.bMarks[start] + state.tShift[start];
  const max = state.eMarks[start];
  if (pos + 2 > max) return false;
  const c0 = state.src.charCodeAt(pos);
  if (c0 !== 0x24 && c0 !== 0x5c) return false;
  const c1 = state.src.charCodeAt(pos + 1);
  const open = c0 === 0x24 && c1 === 0x24 ? '$$' : c0 === 0x5c && c1 === 0x5b ? '\\[' : '';
  if (!open) return false;
  const first = state.src.slice(pos, max);
  const close = open === '$$' ? '$$' : '\\]';
  let last = start;
  let body = first.slice(2).trimEnd();
  if (!(body.endsWith(close) && body.length >= 2)) {
    for (last = start + 1; ; last++) {
      if (last >= end || state.isEmpty(last) || state.sCount[last] - state.blkIndent >= 4) return false;
      const l = state.src.slice(state.bMarks[last] + state.tShift[last], state.eMarks[last]).trimEnd();
      body += '\n' + l;
      if (l.endsWith(close)) break;
    }
  }
  const v = body.slice(0, -2).trim();
  if (!v || v.includes(close)) return false;
  if (silent) return true;
  const t = state.push('math_block', '', 0);
  t.content = v;
  t.map = [start, last + 1];
  state.line = last + 1;
  return true;
}

// GitHub's strikethrough: one tilde or two, a pair of the same (markdown-it's own takes only two).
const TILDE1 = 0x7e + 0x10000;
function strikeTokenize(state: StateInline, silent: boolean): boolean {
  if (silent || state.src.charCodeAt(state.pos) !== 0x7e) return false;
  const scanned = state.scanDelims(state.pos, true);
  const len = scanned.length;
  const t = state.push('text', '', 0);
  t.content = '~'.repeat(len);
  if (len <= 2)
    state.delimiters.push({ marker: len === 1 ? TILDE1 : 0x7e, length: 0, token: state.tokens.length - 1, end: -1, open: scanned.can_open, close: scanned.can_close });
  state.pos += len;
  return true;
}
function strikePost(state: StateInline): boolean {
  const one = (ds: StateInline['delimiters']) => {
    for (const d of ds) {
      if ((d.marker !== 0x7e && d.marker !== TILDE1) || d.end === -1) continue;
      const a = state.tokens[d.token];
      const b = state.tokens[ds[d.end].token];
      Object.assign(a, { type: 's_open', tag: 's', nesting: 1, markup: a.content, content: '' });
      Object.assign(b, { type: 's_close', tag: 's', nesting: -1, markup: b.content, content: '' });
    }
  };
  one(state.delimiters);
  for (const m of state.tokens_meta) if (m?.delimiters) one(m.delimiters);
  return false;
}

type RuleBlock = (state: StateBlock, start: number, end: number, silent: boolean) => boolean;
function reader(stream: boolean): MarkdownIt {
  const md = new MarkdownIt('default', { html: true, linkify: true, typographer: false });
  md.linkify.set({ fuzzyLink: true, fuzzyEmail: true, fuzzyIP: false });
  // Every target is read; what one becomes is Lumen's own rule (linkNode): only the web and mail are followed.
  md.validateLink = () => true;
  md.normalizeLink = (u: string) => u;
  md.use(footnote);
  // GitHub has no inline footnotes (`^[…]`).
  md.inline.ruler.disable(['footnote_inline']);
  // A footnote's text keeps its lines (so a reply cut while it streams knows where each ends).
  const rules = (md.block.ruler as unknown as { __rules__: { name: string; fn: RuleBlock }[] }).__rules__;
  const def = rules.find((r) => r.name === 'footnote_def')!.fn;
  md.block.ruler.at(
    'footnote_def',
    (state, start, end, silent) => {
      const n = state.tokens.length;
      const ok = def(state, start, end, silent);
      if (ok && !silent && state.tokens[n]) state.tokens[n].map = [start, state.line];
      return ok;
    },
    { alt: ['paragraph', 'reference'] },
  );
  // Round 17, lane visuals: a paragraph holding an open ``` run (```lumen-visual on its label's line) is not ended by
  // a fence line: that line closes the run, as Lumen has read it since (Sam's picture 29).
  const fence = rules.find((r) => r.name === 'fence')!.fn;
  md.block.ruler.at(
    'fence',
    (state, start, end, silent) => {
      if (silent && state.parentType === 'paragraph' && start > state.line) {
        if (state.sCount[start] - state.blkIndent >= 4) return false;
        const pos = state.bMarks[start] + state.tShift[start];
        const ch = state.src.charCodeAt(pos);
        if (ch !== 0x60 && ch !== 0x7e) return false;
        const above = state.src.slice(state.bMarks[state.line], state.bMarks[start]);
        if ((above.match(/`{3,}/g) ?? []).length % 2 === 1) return false;
      }
      return fence(state, start, end, silent);
    },
    { alt: ['paragraph', 'reference', 'blockquote', 'list'] },
  );
  // While a reply streams its notes stay where they are written; read whole, they go to the foot.
  if (stream) md.core.ruler.disable(['footnote_tail']);
  // Linkify looks only where one of GitHub's autolinks can be (`://`, `www.`, an e-mail's `@`): it is the costliest step
  // of a read, and a streaming reply reads its last block at every event.
  const core = (md.core.ruler as unknown as { __rules__: { name: string; fn: (s: { src: string }) => void }[] }).__rules__;
  const lk = core.find((r) => r.name === 'linkify')!.fn;
  md.core.ruler.at('linkify', (state) => {
    if (/:\/\/|www\.|@/i.test(state.src)) lk(state);
  });
  // A code span that held line ends keeps them aside (`raw`): a Mermaid diagram written as one (lane visuals) needs them.
  const inlineRules = (md.inline.ruler as unknown as { __rules__: { name: string; fn: (s: StateInline, silent: boolean) => boolean }[] }).__rules__;
  const ticks = inlineRules.find((r) => r.name === 'backticks')!.fn;
  md.inline.ruler.at('backticks', (state, silent) => {
    const from = state.pos;
    const ok = ticks(state, silent);
    // The last token (words before it may have been pushed first).
    const t = state.tokens[state.tokens.length - 1];
    if (ok && !silent && t?.type === 'code_inline') {
      const m = t.markup.length;
      const raw = state.src.slice(from + m, state.pos - m);
      if (raw.includes('\n')) t.meta = { raw };
    }
    return ok;
  });
  md.inline.ruler.after('escape', 'math_inline', mathInline);
  md.block.ruler.before('fence', 'math_block', mathBlock);
  md.inline.ruler.at('strikethrough', strikeTokenize);
  md.inline.ruler2.at('strikethrough', strikePost);
  return md;
}
let readers: [MarkdownIt, MarkdownIt] | null = null;
const mdOf = (stream: boolean) => (readers ??= [reader(false), reader(true)])[stream ? 1 : 0];

// ---------- tokens into Lumen's tree ----------

let nextId = 1;
type Env = { references?: Record<string, unknown>; footnotes?: { refs?: Record<string, number>; list?: unknown[] } };
/** How the tokens being read were made: streamed (notes in place, numbered by `num`) or read whole. */
type Ctx = { stream: boolean; env: Env; top: boolean; num: (label: string) => number; src: string; depth: number };
/** The deepest lists and quotes are drawn; deeper, their lines are shown as written (round 17, safety). */
const DEPTH = 32;
/** A reply past this many characters: the rest is shown as written, not read (round 17, safety). */
export const MAX = 1_000_000;
/** The lines [from, to) of the text a token was read from. */
function linesOf(x: Ctx, from: number, to: number): string {
  return x.src.split('\n').slice(from, to).join('\n').replace(/\n+$/, '');
}
const MATH_LANGS = new Set(['math', 'latex', 'tex', 'katex']);
const CALLOUT = /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\][ \t]*/i;
/** The most columns and rows a table is drawn with; past them it is cut, and says so in its last row. */
const COLS = 64;
const ROWS = 2000;
/** A paragraph whose first line is longer than this is cut at the next space into pieces (see Block 'p'). */
export const LONG = 4096;

const flatText = (xs: readonly Inline[]): string => xs.map((x) => ('v' in x && x.t !== 'math' ? x.v : x.t === 'br' ? ' ' : 'c' in x ? flatText(x.c) : '')).join('');
function altOf(ts: Token[] | null): string {
  let o = '';
  for (const t of ts ?? []) o += t.type === 'image' ? altOf(t.children) : t.type === 'softbreak' || t.type === 'hardbreak' ? ' ' : t.content;
  return o;
}

type Frame = { k: string; c: Inline[]; href?: string; title?: string; markup?: string; raw?: string };
const TAG_OPEN = /^<(kbd|sub|sup)\s*>$/i;
const TAG_CLOSE = /^<\/(kbd|sub|sup)\s*>$/i;

/** A paragraph's (or a heading's, a cell's) inline tokens as Lumen's pieces. `plain`: no paths or short forms. */
function inl(ts: Token[], x: Ctx | null, plain = false): Inline[] {
  const root: Frame = { k: '', c: [] };
  const st: Frame[] = [root];
  let buf = '';
  let links = 0;
  const top = () => st[st.length - 1];
  const flush = () => {
    if (buf) pushText(top().c, buf, plain || links > 0);
    buf = '';
  };
  const push = (n: Inline) => {
    flush();
    top().c.push(n);
  };
  // Round 17 (safety): emphasis may nest without end (`*****…a*****…`); past DEPTH, an opening is its marks again, and
  // so is its close, so nothing drawn is deeper than DEPTH.
  const ghosts: Record<string, number> = {};
  const open = (f: Frame) => {
    if (st.length > DEPTH) {
      ghosts[f.k] = (ghosts[f.k] ?? 0) + 1;
      buf += f.k === 'link' ? '' : (f.raw ?? '');
      return;
    }
    flush();
    if (f.k === 'link') links++;
    st.push(f);
  };
  /** A close whose opening was past DEPTH: its marks, as words. */
  const ghost = (k: string, markup: string) => {
    if (!ghosts[k]) return false;
    ghosts[k]--;
    buf += k === 'link' ? '' : markup;
    return true;
  };
  /** Ends the frame `k` (an HTML tag never closed inside it is its words again); null if none is open. */
  const close = (k: string): Frame | null => {
    flush();
    let j = st.length - 1;
    while (j > 0 && st[j].k !== k) j--;
    if (j === 0) return null;
    while (st.length - 1 > j) unwrap(st.pop()!);
    const f = st.pop()!;
    if (f.k === 'link') links--;
    return f;
  };
  const unwrap = (f: Frame) => {
    if (f.k === 'link') links--;
    top().c.push({ t: 'text', v: f.raw ?? '' }, ...f.c);
  };
  for (const t of ts) {
    switch (t.type) {
      case 'text':
        buf += t.content;
        break;
      case 'softbreak':
        buf += ' ';
        break;
      case 'hardbreak':
        push({ t: 'br' });
        break;
      case 'code_inline': {
        // Round 16 (ghlinks): a code span that is one whole path.
        const at = plain || links ? null : pathAt(t.content);
        const raw = (t.meta as { raw?: string } | null)?.raw;
        push(at ? { t: 'path', v: t.content, ref: at, code: true } : raw ? { t: 'code', v: t.content, raw } : { t: 'code', v: t.content });
        break;
      }
      case 'strong_open':
      case 'em_open':
      case 's_open':
        open({ k: t.type.slice(0, -5), c: [], raw: t.markup });
        break;
      case 'strong_close':
      case 'em_close':
      case 's_close': {
        const k = t.type.slice(0, -6);
        if (ghost(k, t.markup)) break;
        const f = close(k);
        if (f) top().c.push({ t: k === 's' ? 'del' : (k as 'strong'), c: f.c });
        break;
      }
      case 'link_open':
        open({ k: 'link', c: [], href: t.attrGet('href') ?? '', title: t.attrGet('title') ?? undefined, markup: t.markup, raw: '' });
        break;
      case 'link_close': {
        if (ghost('link', '')) break;
        const f = close('link');
        if (f) top().c.push(...linkNode(f, plain));
        break;
      }
      case 'image': {
        const title = t.attrGet('title');
        push({ t: 'img', src: (t.attrGet('src') ?? '').trim(), alt: altOf(t.children).trim(), ...(title ? { title } : {}) });
        break;
      }
      case 'math_inline':
        push(t.meta?.display ? { t: 'math', v: t.content, display: true } : { t: 'math', v: t.content });
        break;
      case 'footnote_ref': {
        const m = t.meta as { id: number; subId: number; label: string };
        const n = x?.stream ? x.num(m.label) : m.id + 1;
        push({ t: 'sup', c: [{ t: 'text', v: String(n) }], fn: n, sub: m.subId });
        break;
      }
      case 'html_inline': {
        const h = t.content;
        if (h.startsWith('<!--')) break;
        if (/^<br\s*\/?>$/i.test(h)) {
          push({ t: 'br' });
          break;
        }
        const o = TAG_OPEN.exec(h);
        if (o) {
          open({ k: o[1].toLowerCase(), c: [], raw: h });
          break;
        }
        const c = TAG_CLOSE.exec(h);
        const k = c?.[1].toLowerCase();
        if (k && ghost(k, h)) break;
        const f = k && st.some((s) => s.k === k) ? close(k) : null;
        if (f) top().c.push({ t: k as 'kbd', c: f.c });
        else buf += h;
        break;
      }
      default:
        buf += t.content;
    }
  }
  flush();
  while (st.length > 1) unwrap(st.pop()!);
  return merge(root.c);
}
/** Neighbouring words made one piece (an HTML tag shown as its words, a link not made, lie beside other words). */
function merge(c: Inline[]): Inline[] {
  let needsMerge = false;
  for (let i = 0; i < c.length; i++) {
    const x = c[i];
    if (x.t === 'text' && (!x.v || (i > 0 && c[i - 1].t === 'text'))) {
      needsMerge = true;
      break;
    }
  }
  if (!needsMerge) return c;
  const out: Inline[] = [];
  for (const x of c) {
    const last = out[out.length - 1];
    if (x.t === 'text' && last?.t === 'text') out[out.length - 1] = { t: 'text', v: last.v + x.v };
    else if (x.t !== 'text' || x.v) out.push(x);
  }
  return out;
}
/** A link as Lumen draws it: the web and mail are links; a file, absolute, Windows or relative path is the path's link
 *  (round 16); anything else (an anchor, another scheme, `javascript:`) is its words with the target to point at. */
function linkNode(f: Frame, plain: boolean): Inline[] {
  let href = f.href ?? '';
  const c = f.c.length ? f.c : [{ t: 'text' as const, v: href }];
  if (f.markup === 'linkify') {
    // GitHub's autolinks only: http(s)://, www. and e-mail; a bare `name.md` or `x.com` stays words.
    const words = flatText(c);
    if (/^www\./i.test(words)) href = 'https://' + words;
    else if (!/^https?:\/\//i.test(words) && !(/^mailto:/i.test(href) && words.includes('@'))) return c;
  }
  const title = f.title ? { title: f.title } : {};
  if (/^https?:\/\//i.test(href) && f.markup !== 'linkify' && f.markup !== 'autolink') {
    const to = elsewhere(flatText(c).trim(), href);
    if (to) return [{ t: 'link', href, c, ...title, to }];
  }
  if (/^(https?:\/\/|mailto:)/i.test(href)) return [{ t: 'link', href, c, ...title }];
  const at = plain ? null : pathAt(linkPath(href));
  // A path's link keeps its words as written (`w`), emphasis and pictures in them included.
  const w = f.c.length && !(f.c.length === 1 && f.c[0].t === 'text') ? { w: f.c } : {};
  return [at ? { t: 'path', v: flatText(c).trim() || href, ref: at, href, ...title, ...w } : { t: 'tip', c, tip: href, ...title }];
}

// Round 17 (safety): words that read as an address: a scheme, `www.`, a host with a path after it, or a host on one of
// the common endings (so `README.md` isn't one).
const ADDR = /^(?:(https?:\/\/)|(www\.))?((?:[\p{L}\p{N}-]+\.)+[\p{L}]{2,63})(\/|:\d|$)/iu;
const ENDS = new Set(['com', 'org', 'net', 'io', 'dev', 'app', 'ai', 'co', 'gov', 'edu', 'me', 'info', 'biz', 'us', 'uk', 'de', 'fr', 'jp', 'ca', 'au', 'xyz', 'site', 'online', 'tech', 'cloud', 'page', 'link', 'example']);
/** The host a link really goes to, when its words name another one; else null. */
function elsewhere(words: string, href: string): string | null {
  const m = ADDR.exec(words);
  if (!m || !(m[1] || m[2] || m[4] === '/' || ENDS.has(m[3].split('.').pop()!.toLowerCase()))) return null;
  try {
    const said = new URL('https://' + m[3]).hostname.replace(/^www\./, '');
    const goes = new URL(href).hostname.replace(/^www\./, '');
    return said && goes && said !== goes ? goes : null;
  } catch {
    return null;
  }
}

function matchClose(ts: Token[], i: number, end: number): number {
  let d = 0;
  for (let k = i; k < end; k++) {
    d += ts[k].nesting;
    if (d === 0) return k;
  }
  return end - 1;
}
/** The blocks of ts[i, end) (one level of them), `<details>`'s tags still as marks. */
function readBlocks(ts: Token[], i: number, end: number, x: Ctx): Out[] {
  const out: Out[] = [];
  while (i < end) {
    const t = ts[i];
    const close = t.nesting === 1 ? matchClose(ts, i, end) : i;
    one(ts, i, close, x, out);
    i = close + 1;
  }
  return out;
}
const inner = (ts: Token[], i: number, close: number, x: Ctx): Block[] => fold(readBlocks(ts, i + 1, close, { ...x, top: false, depth: x.depth + 1 }));

function one(ts: Token[], i: number, close: number, x: Ctx, out: Out[]): void {
  const t = ts[i];
  const id = () => nextId++;
  if (x.depth >= DEPTH && (t.type === 'bullet_list_open' || t.type === 'ordered_list_open' || t.type === 'blockquote_open')) {
    out.push({ id: id(), t: 'html', v: t.map ? linesOf(x, t.map[0], t.map[1]) : '' });
    return;
  }
  switch (t.type) {
    case 'paragraph_open':
      out.push(...para(ts[i + 1], x));
      return;
    case 'heading_open':
      out.push({ id: id(), t: 'h', level: Number(t.tag.slice(1)), c: inl(ts[i + 1].children ?? [], x) });
      return;
    case 'bullet_list_open':
    case 'ordered_list_open': {
      const l = list(ts, i, close, x);
      out.push({ id: id(), t: l.ordered ? 'ol' : 'ul', start: l.start, items: l.items, ...(l.loose ? { loose: true as const } : {}) });
      return;
    }
    case 'blockquote_open':
      out.push(quote(inner(ts, i, close, x)));
      return;
    case 'fence': {
      const lang = mdOf(false).utils.unescapeAll(t.info).trim();
      const v = t.content.replace(/\n$/, '');
      out.push(MATH_LANGS.has(lang.toLowerCase()) ? { id: id(), t: 'math', v } : { id: id(), t: 'code', lang, v });
      return;
    }
    case 'code_block':
      out.push({ id: id(), t: 'code', lang: '', v: t.content.replace(/\n$/, '') });
      return;
    case 'math_block':
      out.push({ id: id(), t: 'math', v: t.content });
      return;
    case 'hr':
      out.push({ id: id(), t: 'hr' });
      return;
    case 'table_open':
      out.push({ id: id(), t: 'table', ...table(ts, i, close, x) });
      return;
    case 'html_block':
      html(t.content, x, out);
      return;
    case 'footnote_reference_open': {
      // Streaming: the note where it is written, numbered by its first mark.
      const label = (t.meta as { label: string }).label;
      const bs = inner(ts, i, close, x);
      out.push({ id: id(), t: 'fn', notes: [note(x.num(label), label, bs)] });
      return;
    }
    case 'footnote_block_open': {
      const notes: Note[] = [];
      for (let k = i + 1; k < close; k++) {
        if (ts[k].type !== 'footnote_open') continue;
        const e = matchClose(ts, k, close);
        const m = ts[k].meta as { id: number; label?: string };
        let backs = 0;
        for (let j = k; j < e; j++) if (ts[j].type === 'footnote_anchor') backs++;
        notes.push({ ...note(m.id + 1, m.label ?? String(m.id + 1), inner(ts, k, e, x)), backs });
        k = e;
      }
      if (notes.length) out.push({ id: id(), t: 'fn', notes, foot: true });
      return;
    }
  }
}
function note(n: number, label: string, bs: Block[]): Note {
  return bs.length === 1 && bs[0].t === 'p' ? { n, label, c: bs[0].c } : bs.length === 0 ? { n, label, c: [] } : { n, label, c: [], blocks: bs };
}

/** A paragraph: pictures alone are a block of them; rows of pipes with no line under the head are a table (as the
 *  current Lumen reads them); a first line past LONG is cut into pieces. `lead`: a probe's first characters to leave
 *  out, and `cont`, every piece continues a paragraph cut before (MdStream). */
function para(tok: Token, x: Ctx, lead = 0, cont = false): Block[] {
  const content = tok.content.slice(lead);
  const nl = content.indexOf('\n');
  const cuts = x.top ? cutsIn(content, nl < 0 ? content.length : nl) : [];
  if (cuts.length || cont) {
    const out: Block[] = [];
    let from = 0;
    for (const cut of [...cuts, content.length]) {
      const piece = mdOf(x.stream).parseInline(content.slice(from, cut), x.env)[0];
      const c = inl(piece?.children ?? [], x);
      out.push({ id: nextId++, t: 'p', ...lift(c), ...(cut < content.length ? { cut: true as const } : {}), ...(from > 0 || cont ? { cont: true as const } : {}) });
      from = cut;
    }
    return out;
  }
  if (nl > 0 && content.trimStart().startsWith('|')) {
    const lines = content.split('\n');
    if (lines.every((l) => l.trim().startsWith('|') && !DELIM.test(l))) return [{ id: nextId++, t: 'table', ...pipeRows(lines) }];
  }
  const c = inl(tok.children ?? [], x);
  if (c.some((y) => y.t === 'img') && c.every((y) => y.t === 'img' || y.t === 'br' || (y.t === 'text' && !y.v.trim())))
    return [{ id: nextId++, t: 'pics', items: c.flatMap((y) => (y.t === 'img' ? [{ src: y.src, alt: y.alt, ...(y.title ? { title: y.title } : {}) }] : [])) }];
  return [{ id: nextId++, t: 'p', ...lift(c) }];
}
/** Where a paragraph's first line (of `fl` characters) is cut: at the first space after every LONG characters. */
function cutsIn(content: string, fl: number): number[] {
  const out: number[] = [];
  let at = 0;
  for (;;) {
    if (fl - at <= LONG) return out;
    const sp = content.slice(at + LONG, fl).search(/\s/);
    if (sp < 0) return out;
    at = at + LONG + sp + 1;
    out.push(at);
  }
}

function list(ts: Token[], i: number, close: number, x: Ctx): List {
  const ordered = ts[i].type === 'ordered_list_open';
  const level = ts[i].level;
  const items: Item[] = [];
  let loose = false;
  for (let k = i + 1; k < close; k++) if (ts[k].type === 'paragraph_open' && ts[k].level === level + 2 && !ts[k].hidden) loose = true;
  for (let k = i + 1; k < close; k++) {
    const t = ts[k];
    if (t.type !== 'list_item_open' || t.level !== level + 1) continue;
    const e = matchClose(ts, k, close);
    items.push(item(inner(ts, k, e, x)));
    k = e;
  }
  return { ordered, start: ordered ? Number(ts[i].attrGet('start') ?? 1) : 1, items, ...(loose ? { loose: true as const } : {}) };
}
const BOX = /^\[([ xX])\](?:[ \t]+|$)/;
function item(bs: Block[]): Item {
  const first = bs[0];
  const it: Item = { c: [] };
  let rest = bs;
  if (first?.t === 'p') {
    it.c = first.c;
    if (first.vis) it.vis = first.vis;
    rest = bs.slice(1);
    // A task box: `[ ]` or `[x]` at the start of its words.
    const w = it.c[0];
    const box = w?.t === 'text' ? BOX.exec(w.v) : null;
    if (box && w.t === 'text') {
      it.check = box[1] !== ' ';
      const v = w.v.slice(box[0].length);
      it.c = v ? [{ t: 'text', v }, ...it.c.slice(1)] : it.c.slice(1);
    }
  }
  const only = rest.length === 1 ? rest[0] : null;
  if (only && (only.t === 'ul' || only.t === 'ol')) it.sub = { ordered: only.t === 'ol', start: only.start, items: only.items, ...(only.loose ? { loose: true as const } : {}) };
  else if (rest.length) it.more = rest;
  return it;
}
function quote(bs: Block[]): Block {
  const id = nextId++;
  const first = bs[0];
  const w = first?.t === 'p' ? first.c[0] : undefined;
  const call = w?.t === 'text' ? CALLOUT.exec(w.v) : null;
  if (call && first.t === 'p' && w?.t === 'text') {
    // GitHub's alerts: `[!NOTE]` on the first line of a quote.
    const v = w.v.slice(call[0].length);
    const c = v ? [{ t: 'text' as const, v }, ...first.c.slice(1)] : first.c.slice(1);
    const rest = c.length ? [{ ...first, c }, ...bs.slice(1)] : bs.slice(1);
    const kind = call[1].toLowerCase() as Callout;
    return rest.length === 1 && rest[0].t === 'p' ? { id, t: 'quote', call: kind, c: rest[0].c } : { id, t: 'quote', call: kind, c: [], blocks: rest };
  }
  return bs.length === 1 && first.t === 'p' && !first.vis ? { id, t: 'quote', c: first.c } : { id, t: 'quote', c: [], blocks: bs };
}

function table(ts: Token[], i: number, close: number, x: Ctx): { align: Align[]; head: Inline[][]; rows: Inline[][][] } {
  const rows: Inline[][][] = [];
  let align: Align[] = [];
  let row: Inline[][] | null = null;
  let more = 0;
  for (let k = i + 1; k < close; k++) {
    const t = ts[k];
    if (t.type === 'tr_open') {
      if (rows.length > ROWS) more++;
      else rows.push((row = []));
    } else if ((t.type === 'th_open' || t.type === 'td_open') && row) {
      if (rows.length === 1) {
        const s = t.attrGet('style') ?? '';
        align.push(/center/.test(s) ? 'c' : /right/.test(s) ? 'r' : /left/.test(s) ? 'l' : '');
      }
      if (row.length < COLS) row.push(inl(ts[k + 1].children ?? [], x));
    }
  }
  const [head = [], ...body] = rows;
  align = align.slice(0, COLS);
  const n = head.length;
  if (body.length > ROWS) {
    more += body.length - ROWS;
    body.length = ROWS;
  }
  if (more > 0) body.push([[{ t: 'text', v: `… ${more} more rows` }], ...Array.from({ length: n - 1 }, () => [])]);
  return { align, head, rows: body };
}

// Rows of pipes with no line under the head (the current Lumen's tables): the first row is the head.
const DELIM = /^ {0,3}\|?[ \t]*:?-+:?[ \t]*(\|[ \t]*:?-+:?[ \t]*)*\|?[ \t]*$/;
/** A row's cells: split at each `|` that is not escaped and not inside `code`, the outer pipes left off. */
export function cells(line: string): string[] {
  let t = line.trim();
  if (t.startsWith('|')) t = t.slice(1);
  if (t.endsWith('|') && !t.endsWith('\\|')) t = t.slice(0, -1);
  const out: string[] = [];
  let cur = '';
  let ticks = 0;
  for (let i = 0; i < t.length; i++) {
    const ch = t[i];
    if (ch === '\\' && t[i + 1] === '|') {
      cur += '\\|';
      i++;
    } else if (ch === '`') {
      let n = 1;
      while (t[i + n] === '`') n++;
      if (!ticks) ticks = n;
      else if (ticks === n) ticks = 0;
      cur += t.slice(i, i + n);
      i += n - 1;
    } else if (ch === '|' && !ticks) {
      out.push(cur.trim());
      cur = '';
    } else cur += ch;
  }
  out.push(cur.trim());
  return out;
}
function pipeRows(lines: string[]): { align: Align[]; head: Inline[][]; rows: Inline[][][] } {
  const head = cells(lines[0]);
  const rows = lines.slice(1, ROWS + 1).map(cells);
  const n = Math.min(COLS, Math.max(head.length, ...rows.map((r) => r.length)));
  const fit = (r: string[]) => Array.from({ length: n }, (_, k) => inline((r[k] ?? '').replace(/\\\|/g, '|')));
  return { align: Array.from({ length: n }, () => '' as Align), head: fit(head), rows: rows.map(fit) };
}

// `<details>`, `</details>`, a `<summary>…</summary>` and comments, in a block of HTML.
const HTML_PARTS = /(<details\b[^>]*>|<\/details\s*>|<summary\b[^>]*>[\s\S]*?<\/summary\s*>|<!--[\s\S]*?(?:-->|$))/i;
/** A block of HTML: GitHub's folding tags as marks, Markdown between them read as Markdown, any other HTML its text. */
function html(content: string, x: Ctx, out: Out[]): void {
  const parts = content.split(HTML_PARTS);
  for (let k = 0; k < parts.length; k++) {
    const p = parts[k];
    if (!p || !p.trim()) continue;
    if (k % 2 === 1) {
      if (p.startsWith('<!--')) continue;
      if (/^<\/details/i.test(p)) out.push({ id: nextId++, t: 'dmark', m: 'close' });
      else if (/^<details/i.test(p)) out.push({ id: nextId++, t: 'dmark', m: 'open', open: /\sopen\b/i.test(p.replace(/=\s*("[^"]*"|'[^']*')/g, '')) });
      else out.push({ id: nextId++, t: 'dmark', m: 'sum', c: inline(p.replace(/^<summary\b[^>]*>|<\/summary\s*>$/gi, '').trim()) });
    } else if (/<\/?[A-Za-z][^>]*>|<!/.test(p)) out.push({ id: nextId++, t: 'html', v: p.replace(/^\n+|\s+$/g, '') });
    else out.push(...readBlocks(...parsed(p, x)));
  }
}
function parsed(src: string, x: Ctx): [Token[], number, number, Ctx] {
  const ts = mdOf(x.stream).parse(src, { ...x.env });
  return [ts, 0, ts.length, { ...x, top: false, src }];
}
/** `<details>`'s marks folded: what lies between its tags is its blocks, its summary the line that opens it. */
function fold(bs: Out[]): Block[] {
  if (!bs.some((b) => b.t === 'dmark')) return bs as Block[];
  const root: Block[] = [];
  const st: Extract<Block, { t: 'details' }>[] = [];
  const to = () => (st.length ? st[st.length - 1].blocks : root);
  for (const b of bs) {
    if (b.t !== 'dmark') to().push(b);
    else if (b.m === 'open') {
      const d: Extract<Block, { t: 'details' }> = { id: b.id, t: 'details', open: !!b.open, sum: null, blocks: [] };
      to().push(d);
      st.push(d);
    } else if (b.m === 'sum') {
      const d = st[st.length - 1];
      if (d && !d.sum && !d.blocks.length) d.sum = b.c ?? [];
      else to().push({ id: b.id, t: 'p', c: [{ t: 'strong', c: b.c ?? [] }] });
    } else st.pop();
  }
  return root;
}

// ---------- reading ----------

const fresh = (stream: boolean, src: string): Ctx => {
  const seen = new Map<string, number>();
  return { stream, env: {}, top: true, num: (l) => seen.get(l) ?? (seen.set(l, seen.size + 1), seen.size), src, depth: 0 };
};
/** Where a reply past MAX is cut: at a line's end near it. */
function overAt(text: string): number {
  const nl = text.lastIndexOf('\n', MAX);
  return nl > MAX / 2 ? nl + 1 : MAX;
}
/** Inline Markdown alone (a cell, a summary, a title). `plain`: no paths or GitHub short forms in it. */
export function inline(src: string, plain = false): Inline[] {
  const t = mdOf(false).parseInline(src, {})[0];
  return inl(t?.children ?? [], null, plain);
}
/** One block of Markdown, read alone. */
export function block(raw: string): Block {
  const x = fresh(false, raw);
  const ts = mdOf(false).parse(raw, x.env);
  return fold(readBlocks(ts, 0, ts.length, x))[0] ?? { id: nextId++, t: 'p', c: [] };
}
/** A block that is only display math, $$…$$ or \[…\]: its TeX; otherwise null. */
export function displayMath(raw: string): string | null {
  const b = block(raw.trim());
  return b.t === 'math' ? b.v : null;
}

/**
 * A reply while it streams. `update(text)` with the whole text so far: closed blocks keep their objects, only the
 * text from the start of the last top-level block is read again. If the closed text changed, it starts over.
 */
export class MdStream {
  blocks: Block[] = [];
  private closed: Out[] = [];
  private closedEnd = 0;
  private src = '';
  private tail: Out[] = [];
  private tailRaw = '';
  /** Where pieces of a cut paragraph start: read as paragraphs whatever their first word is. */
  private cont = new Set<number>();
  /** Link definitions and footnotes' labels in the closed text, known to what is read after it. */
  private refs: Record<string, unknown> = {};
  private hasRefs = false;
  private notes = new Set<string>();
  private noteRefs: Record<string, number> | null = null;
  private seen = new Map<string, number>();
  private read0: Block[] | null = null;
  /** Whether a closed block is a `<details>` tag's mark (so the blocks are folded at each event). */
  private marks = false;
  private num = (l: string) => this.seen.get(l) ?? (this.seen.set(l, this.seen.size + 1), this.seen.size);

  private full = '';
  private over = 0;
  private restId = 0;
  /** r18-stream: the reply has ended, so its last lines are read as they are (steady.ts only while it streams). */
  private ended = false;
  update(full: string, ended = false): Block[] {
    if (ended !== this.ended) (this.ended = ended), (this.read0 = null);
    if (!full.startsWith(this.full)) this.over = 0;
    this.full = full;
    // Past MAX the rest is shown as written, a block of its own after what was read.
    if (full.length > MAX) this.over ||= overAt(full);
    const text = this.over ? full.slice(0, this.over) : full;
    const rest = this.over ? [{ id: (this.restId ||= nextId++), t: 'html' as const, v: full.slice(this.over) }] : [];
    // Round 18 (steady): only a change in the closed text starts over. A read that ends sooner than the last one (the
    // paced words after a read of the whole reply as ended) reads its tail again and keeps every block's id.
    if (text.length < this.closedEnd || !(text.length >= this.src.length ? text.startsWith(this.src) : this.src.startsWith(text))) {
      this.closed = [];
      this.closedEnd = 0;
      this.tail = [];
      this.tailRaw = '';
      this.cont.clear();
      this.read0 = null;
      this.marks = false;
      this.refs = {};
      this.hasRefs = false;
      this.notes.clear();
      this.noteRefs = null;
      this.seen.clear();
    }
    this.src = text;
    const nextTail = this.closedEnd ? text.slice(this.closedEnd) : text;
    if (nextTail !== this.tailRaw || !this.read0) {
      this.read(text, nextTail);
      const all = this.tail.length ? [...this.closed, ...this.tail] : this.closed;
      this.read0 = this.marks || this.tail.some((b) => b.t === 'dmark') ? fold(all) : (all as Block[]);
    }
    this.blocks = rest.length ? [...this.read0, ...rest] : this.read0;
    return this.blocks;
  }

  private read(text: string, rest: string) {
    // Round 18 (lane thread): what this read gives keeps the ids of the blocks the last read gave from the same place
    // (both start where the closed text ends), block by block while they are the same kind. A block still being
    // written, and one just closed, is then the same block on screen, so a chart that is drawn is never taken down and
    // drawn again as its reply goes on (on a phone the page jumped as each card fell to nothing and came back).
    const before = this.tail;
    if (!rest.trim()) {
      this.tail = [];
      this.tailRaw = rest;
      return;
    }
    // A last line that is only `-` or `=` is not read yet: it may be the start of a list or a rule, not words
    // underlined into a heading.
    const nl = rest.lastIndexOf('\n');
    const lastLine = rest.slice(nl + 1);
    const read0 = nl >= 0 && /^ {0,3}(-+|=+)[ \t]*$/.test(lastLine) ? rest.slice(0, nl + 1) : rest;
    const read = this.ended ? read0 : steady(read0);
    const lead = this.cont.has(this.closedEnd) ? 1 : 0;
    const src = lead ? 'a' + read : read;
    const env: Env = { references: this.hasRefs ? { ...this.refs } : {} };
    if (this.noteRefs) env.footnotes = { refs: { ...this.noteRefs } };
    const ts = mdOf(true).parse(src, env);
    const x: Ctx = { stream: true, env, top: true, num: this.num, src, depth: 0 };
    const tops: number[] = [];
    for (let k = 0; k < ts.length; k++) if (ts[k].level === 0 && ts[k].nesting >= 0 && ts[k].map) tops.push(k);
    if (!tops.length) {
      this.tail = [];
      this.tailRaw = rest;
      return;
    }
    // Where each line of src starts, built lazily (only needed when closing a block or cutting a long paragraph).
    let linesCache: number[] | null = null;
    const linesOfSrc = () => {
      if (linesCache) return linesCache;
      linesCache = [0];
      for (let k = src.indexOf('\n'); k >= 0; k = src.indexOf('\n', k + 1)) linesCache.push(k + 1);
      return linesCache;
    };
    const atText = (srcPos: number) => this.closedEnd + srcPos - lead;
    const blocksOf = (from: number, to: number): Out[] => {
      if (lead && from === 0 && ts[0].type === 'paragraph_open') {
        const e = matchClose(ts, 0, to);
        return [...para(ts[1], x, 1, true), ...readBlocks(ts, e + 1, to, x)];
      }
      return readBlocks(ts, from, to, x);
    };
    // Every top-level block before the last is closed.
    const last = tops[tops.length - 1];
    let lastLead = lead;
    let closedNow = 0;
    let closedChanged = false;
    if (last > 0) {
      const end = atText(linesOfSrc()[ts[last].map![0]]);
      const done = blocksOf(0, last);
      if (done.some((b) => b.t === 'dmark')) this.marks = true;
      this.closed.push(...done);
      closedNow = done.length;
      this.learn(text.slice(this.closedEnd, end));
      this.closedEnd = end;
      lastLead = 0;
      closedChanged = true;
    }
    // The last, open: a paragraph past LONG closes the pieces before its last cut.
    let tail = lastLead && last === 0 ? blocksOf(0, ts.length) : readBlocks(ts, last, ts.length, x);
    carry(before, last > 0 ? [...this.closed.slice(this.closed.length - closedNow), ...tail] : tail);
    const t = ts[last];
    if (t.type === 'paragraph_open' && tail.length > 1 && tail.every((b) => b.t === 'p')) {
      const content = ts[last + 1].content.slice(lastLead);
      const nl1 = content.indexOf('\n');
      const cuts = cutsIn(content, nl1 < 0 ? content.length : nl1);
      if (cuts.length) {
        const line0 = linesOfSrc()[t.map![0]];
        const indent = lastLead ? lastLead : src.slice(line0).search(/\S/);
        const cut = atText(line0 + indent + cuts[cuts.length - 1]);
        this.closed.push(...tail.slice(0, -1));
        this.closedEnd = cut;
        this.cont.add(cut);
        tail = tail.slice(-1);
        closedChanged = true;
      }
    }
    // The spaces at the end of words still being written are kept, so the next words arrive after them.
    const sp = /[ \t]+$/.exec(read);
    const lastB = tail[tail.length - 1];
    if (sp && lastB?.t === 'p') {
      const z = lastB.c[lastB.c.length - 1];
      lastB.c = z?.t === 'text' ? [...lastB.c.slice(0, -1), { t: 'text', v: z.v + sp[0] }] : [...lastB.c, { t: 'text', v: sp[0] }];
    }
    this.tail = tail;
    this.tailRaw = closedChanged ? text.slice(this.closedEnd) : rest;
  }
  /** The link definitions and footnotes' labels of text just closed. */
  private learn(raw: string) {
    if (!raw.includes(']:')) return;
    const env: Env = {};
    mdOf(true).parse(raw, env);
    if (env.references) {
      for (const [k, v] of Object.entries(env.references)) {
        if (!(k in this.refs)) {
          this.refs[k] = v;
          this.hasRefs = true;
        }
      }
    }
    if (env.footnotes?.refs) {
      for (const k of Object.keys(env.footnotes.refs)) {
        const lbl = k.slice(1);
        if (!this.notes.has(lbl)) {
          this.notes.add(lbl);
          (this.noteRefs ??= {})[':' + lbl] = -1;
        }
      }
    }
  }
}

/** Round 18 (lane thread): `next` takes the ids of `prev`, place by place while each is the same kind of block (a
 *  code block also of the same language), and inside a quote, a fold and a list item's blocks the same way. */
function carry(prev: readonly Out[], next: readonly Out[]) {
  const n = Math.min(prev.length, next.length);
  for (let i = 0; i < n; i++) {
    const a = prev[i] as Out & { lang?: string; blocks?: Out[]; items?: Item[] };
    const b = next[i] as Out & { lang?: string; blocks?: Out[]; items?: Item[] };
    if (a.t !== b.t || a.lang !== b.lang) return;
    b.id = a.id;
    if (a.blocks && b.blocks) carry(a.blocks, b.blocks);
    if (a.items && b.items) items(a.items, b.items);
  }
}
function items(a: readonly Item[], b: readonly Item[]) {
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    if (a[i].more && b[i].more) carry(a[i].more!, b[i].more!);
    if (a[i].sub && b[i].sub) items(a[i].sub!.items, b[i].sub!.items);
  }
}

/** A finished text, read once: kept for a while so scrolling back and forth reads nothing again. */
const cache = new TextCache<Block[]>(600, 4 * 1024 * 1024);
export function parseWhole(text: string): Block[] {
  const hit = cache.get(text);
  if (hit) return hit;
  const over = text.length > MAX ? overAt(text) : 0;
  const md = over ? text.slice(0, over) : text;
  const x = fresh(false, md);
  const ts = mdOf(false).parse(md, x.env);
  const b = fold(readBlocks(ts, 0, ts.length, x));
  if (over) b.push({ id: nextId++, t: 'html', v: text.slice(over) });
  cache.set(text, b, text.length * 8 + b.length * 128);
  return b;
}
