// r18-stream: while a reply streams, its last lines are drawn as what they will be, so a block doesn't change its
// shape under her eyes (Sam: "make agent streaming a little nicer"). What the stream reads is the text so far with:
// - held back until it can be read for what it is: a table's header before its delimiter row (it would show as a
//   paragraph of pipes, then jump into a table), a fence's opening line while its language is typed, a list marker,
//   a heading's marks or an alert's `[!NOTE]` alone on the last line, and an emphasis mark with nothing after it yet;
// - closed for now: an inline code span, `**strong**` or `~~struck~~` begun on the last line and not yet ended is
//   drawn as code, strong or struck (not as its marks, which would vanish a moment later), and a link whose address is
//   still coming as its words.
// Only the last line or the last few table lines are touched, and never once the reply has ended.

const FENCE = /^ {0,3}(`{3,}|~{3,})/;
const ROW = /^ {0,3}\|/;
const DELIM = /^ {0,3}\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;
/** A last line that is only the start of something. */
const HOLD = [
  /^ {0,3}(`{1,2}|~{1,2})$/, // a fence being typed
  /^ {0,3}(`{3,}|~{3,})[^`]*$/, // a fence's opening line, its language still coming
  /^\s*([-*+]|\d{1,9}[.)]?)\s*$/, // a list's marker, or a number that may be one
  /^ {0,3}#{1,6}\s*$/, // a heading's marks
  /^\s*(>\s*)+\[!?\w*\]?\s*$/, // an alert's mark
  /^\s*(>\s*)+$/, // a quote's mark alone
];

export function steady(rest: string): string {
  const nl = rest.lastIndexOf('\n');
  const head = rest.slice(0, nl + 1);
  const last = rest.slice(nl + 1);
  // Inside a fence that is open: the code shows as it comes; only a closing line being typed waits. (The text is
  // read from the start of its last block, so an open fence is the block's first line; a fence closed before the last
  // line has ended that block unless nothing came after it, when its closing line is the last whole line.)
  const at0 = /^(?:[ \t]*\n)*/.exec(rest)![0].length;
  const nl0 = rest.indexOf('\n', at0);
  const first = nl0 < 0 ? '' : rest.slice(at0, nl0);
  const prevAt = nl > 0 ? rest.lastIndexOf('\n', nl - 1) + 1 : 0;
  const open = FENCE.test(first) && !(prevAt > at0 && /^ {0,3}(`{3,}|~{3,})\s*$/.test(rest.slice(prevAt, nl)));
  if (open) return /^ {0,3}(`+|~+)\s*$/.test(last) ? head : rest;
  if (last && HOLD.some((r) => r.test(last))) return head;
  const t = table(rest);
  if (t !== null) return t;
  // (A very long line is left as it is: the stream cuts those at its own places, counted in the text as written.)
  if (!last.trim() || /^( {4}|\t)/.test(last) || last.length > 2_000) return rest;
  return head + inline(last);
}

/** A table not yet known to be one (its header, its delimiter row being written) waits: the text before it. */
function table(rest: string): string | null {
  // Only the last few lines count: where the fourth line from the end starts.
  let start = rest.length;
  for (let k = 0; k < 4; k++) {
    const j = rest.lastIndexOf('\n', start - 2);
    if (j < 0 || start <= 1) {
      start = 0;
      break;
    }
    start = j + 1;
  }
  const ls = rest.slice(start).split('\n');
  const end = ls.length - (ls[ls.length - 1] === '' ? 1 : 0);
  let i = end;
  while (i > 0 && ROW.test(ls[i - 1])) i--;
  const run = end - i;
  if (!run || run > 2) return null;
  // The run may go on above the lines looked at: then it is longer than two.
  if (!i && start > 0 && ROW.test(rest.slice(rest.lastIndexOf('\n', start - 2) + 1, start - 1))) return null;
  // Two lines with a delimiter row that has ended (a newline after it): a table, drawn.
  if (run === 2 && DELIM.test(ls[i + 1]) && end < ls.length) return null;
  if (run === 2 && !/^ {0,3}\|?[\s:|-]*$/.test(ls[i + 1])) return null;
  return rest.slice(0, start) + ls.slice(0, i).join('\n') + (i ? '\n' : '');
}

/** The last line, its marks begun and not ended closed for now. */
function inline(line: string): string {
  let s = line;
  // A link whose address is still coming: its words for now (a picture's: nothing yet).
  s = s.replace(/!\[[^\]\n]*\]\([^)\s]*$/, '').replace(/\[([^\]\n]+)\]\([^)\s]*$/, '$1');
  const sp = /\s*$/.exec(s)![0];
  let body = s.slice(0, s.length - sp.length);
  // An inline code span open: what follows it is code, so no other mark after its opening counts.
  const spans = body.replace(/`[^`]*`/g, (m) => ' '.repeat(m.length));
  const tick = spans.indexOf('`');
  const scan = tick >= 0 ? spans.slice(0, tick) : spans;
  const opens: [number, string][] = [];
  for (const mark of ['**', '~~']) {
    const at: number[] = [];
    for (let k = scan.indexOf(mark); k >= 0; k = scan.indexOf(mark, k + mark.length)) at.push(k);
    if (at.length % 2) opens.push([at[at.length - 1], mark]);
  }
  if (tick >= 0) {
    // A tick with nothing after it yet: it waits.
    if (!body.slice(tick + 1).trim()) body = body.slice(0, tick);
    else opens.push([tick, '`']);
  }
  opens.sort((a, b) => b[0] - a[0]);
  let close = '';
  for (const [at, mark] of opens) {
    if (at >= body.length) continue;
    const after = body.slice(at + mark.length);
    if (!after.trim() || (mark !== '`' && /^\s/.test(after))) {
      // A mark with nothing after it yet (or a space, so not an opening): it waits, and so does what follows.
      body = body.slice(0, at).replace(/\s+$/, '');
      close = '';
      continue;
    }
    close += mark;
  }
  return body + close + sp;
}
