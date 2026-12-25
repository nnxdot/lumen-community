// r23-dictionary: words as they are said. A text is cut into pieces that compare the same however a recogniser wrote
// them: lower case, a hyphen or an underscore a gap, letters and digits apart ("r23" is r 23), spoken numbers as
// digits ("five point five" is 5 . 5), single letters said one by one joined ("g p t" is gpt), and a dot between
// letters said as "dot" (speech_mac.rs is speech mac dot rs). Each piece knows which of the text's words it came
// from, so a match puts the dictionary's spelling back exactly over the words that were heard.

/** A word of the text as it stands: where its letters start and end (its punctuation left outside). */
export interface Raw {
  at: number;
  end: number;
  core: string;
  /** Sentence punctuation after it: a match never runs past it. */
  stop: boolean;
  /** A path, a file name she spelled, a link or code: never matched or changed. */
  kept: boolean;
}

/** A piece to compare: from raw word `a` to raw word `b`; `starts` and `ends` say whether it begins and ends one. */
export interface Piece {
  t: string;
  a: number;
  b: number;
  starts: boolean;
  ends: boolean;
}

const ONES = ['zero', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve', 'thirteen', 'fourteen', 'fifteen', 'sixteen', 'seventeen', 'eighteen', 'nineteen'];
const TENS = ['', '', 'twenty', 'thirty', 'forty', 'fifty', 'sixty', 'seventy', 'eighty', 'ninety'];
const NUM = new Map<string, number>([...ONES.map((w, i) => [w, i] as const), ...TENS.map((w, i) => [w, i * 10] as const).filter(([w]) => w)]);

const isNum = (t: string) => /^\d+$/.test(t);
const isLetter = (t: string) => /^[a-z]$/.test(t);

/** Code spans in backticks, kept whole. */
function codeSpans(text: string): [number, number][] {
  const out: [number, number][] = [];
  const re = /`[^`]*`?/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) out.push([m.index, m.index + m[0].length]);
  return out;
}

/** A path, a link, a file with its extension, an identifier with underscores: spelled, so left as it is. */
function spelled(core: string): boolean {
  return /[/\\`]|:\/\/|_|@/.test(core) || /[a-z0-9]\.[a-z]{1,5}$/i.test(core);
}

/** The text's words, each with where it is. */
export function raws(text: string): Raw[] {
  const spans = codeSpans(text);
  const inCode = (i: number) => spans.some(([a, b]) => i >= a && i < b);
  const out: Raw[] = [];
  const re = /\S+/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) {
    const w = m[0];
    const lead = /^[("'“‘[{]*/.exec(w)![0].length;
    const trail = /[)"'”’\]},.!?;:…]*$/.exec(w.slice(lead))![0];
    const core = w.slice(lead, w.length - trail.length);
    if (!core) {
      if (out.length && /[.!?;:,]/.test(w)) out[out.length - 1].stop = true;
      continue;
    }
    const at = m.index + lead;
    out.push({ at, end: at + core.length, core, stop: /[.!?;:,…]/.test(trail), kept: inCode(m.index) || spelled(core) });
  }
  return out;
}

/** One word's pieces before numbers are read: lower case, cut at hyphens, letter-digit edges and dots. */
function split(core: string): string[] {
  const out: string[] = [];
  const parts = core.replace(/[’']s$/i, '').split(/[-–_/\s]+/).filter(Boolean);
  for (const p of parts) {
    // A dot between digits is a decimal point; between letters it is said "dot".
    const bits = p.toLowerCase().match(/[a-z]+|\d+|\./g) ?? [];
    bits.forEach((b, i) => {
      if (b !== '.') return out.push(b);
      const before = bits[i - 1];
      const after = bits[i + 1];
      if (before === undefined || after === undefined) return;
      out.push(isNum(before) && isNum(after) ? '.' : 'dot');
    });
  }
  return out;
}

/** The words' pieces, read as said. */
export function pieces(rs: Raw[]): Piece[] {
  let ps: Piece[] = [];
  rs.forEach((r, i) => {
    const bits = split(r.core);
    bits.forEach((t, k) => ps.push({ t, a: i, b: i, starts: k === 0, ends: k === bits.length - 1 }));
  });
  // Spoken numbers: "twenty one" is 21, "five" is 5.
  const nums: Piece[] = [];
  for (let i = 0; i < ps.length; i++) {
    const p = ps[i];
    const n = NUM.get(p.t);
    if (n === undefined) {
      nums.push(p);
      continue;
    }
    const q = ps[i + 1];
    const u = q && NUM.get(q.t);
    if (n >= 20 && n % 10 === 0 && u !== undefined && u > 0 && u < 10 && p.ends && q.starts && !rs[p.b].stop) {
      nums.push({ t: String(n + u), a: p.a, b: q.b, starts: p.starts, ends: q.ends });
      i++;
    } else nums.push({ ...p, t: String(n) });
  }
  ps = nums;
  // "point" or "dot" between numbers is a decimal point; "oh" after a number is the letter o (GPT-4o).
  ps = ps.map((p, i) => {
    const before = ps[i - 1];
    const after = ps[i + 1];
    if ((p.t === 'point' || p.t === 'dot') && before && after && isNum(before.t) && isNum(after.t)) return { ...p, t: '.' };
    if (p.t === 'oh' && before && isNum(before.t)) return { ...p, t: 'o' };
    return p;
  });
  // Letters said one by one: "g p t" is gpt.
  const out: Piece[] = [];
  for (let i = 0; i < ps.length; i++) {
    const p = ps[i];
    if (isLetter(p.t) && p.starts && p.ends) {
      let j = i;
      while (j + 1 < ps.length && isLetter(ps[j + 1].t) && ps[j + 1].starts && ps[j + 1].ends && !rs[ps[j].b].stop) j++;
      if (j > i) {
        out.push({ t: ps.slice(i, j + 1).map((x) => x.t).join(''), a: p.a, b: ps[j].b, starts: true, ends: true });
        i = j;
        continue;
      }
    }
    out.push(p);
  }
  return out;
}

/** A dictionary word or a sound as the pieces it compares by, joined. */
export function joinedOf(s: string): string {
  return pieces(raws(s.replace(/[_/]/g, ' ')).map((r) => ({ ...r, kept: false }))).map((p) => p.t).join('');
}

/** How it sounds, roughly: letters folded where English spells one sound several ways; digits and points as they are.
 *  Two spellings with the same sound are sound-alikes ("co decks" and Codex, "loomy" and Lumi). */
export function sound(s: string): string {
  let t = s.toLowerCase().replace(/[^a-z0-9.]/g, '');
  t = t
    .replace(/ph/g, 'f')
    .replace(/ck/g, 'k')
    .replace(/x/g, 'ks')
    .replace(/qu/g, 'kw')
    .replace(/q/g, 'k')
    .replace(/c(?=[eiy])/g, 's')
    .replace(/c/g, 'k')
    .replace(/z/g, 's')
    .replace(/wh/g, 'w')
    .replace(/([^aeiou\d.])h/g, '$1')
    .replace(/ee|ea|ie|ey/g, 'i')
    .replace(/oo|ew|ue/g, 'u')
    .replace(/ou|au|aw|oa/g, 'o')
    .replace(/ai|ay|ei/g, 'a')
    .replace(/y(?=$|[^aeiou])/g, 'i')
    .replace(/(.)\1+/g, '$1');
  // A silent e at the end ("code", "muse").
  if (t.length > 3 && /[^aeiou\d.]e$/.test(t)) t = t.slice(0, -1);
  return t;
}
