// r23-dictionary: the pass over finished dictation that puts the dictionary's spelling back where a recogniser got a
// word nearly right: "open code" is OpenCode, "opus five point five" is Opus 5.5, "co-decks" is Codex, "lumi" is Lumi.
// One implementation for every device (the app's page runs the same on a Mac, a PC, a phone and a tablet; the shells
// only hear). It changes a stretch only when it is sure:
// - the stretch reads the same as a dictionary word once spacing, case, hyphens and spoken numbers are set aside, or
//   it is one of her own "sounds like", or
// - it sounds the same (spoken.ts `sound`) as a name that is not an everyday word, and is not itself made only of
//   everyday words ("cloud" is never Claude, "move the cursor" stays);
// and never inside code in backticks, a path, a link or a file name she spelled, never across a full stop or a comma,
// never only to change the case of an everyday word ("the inbox" stays), and never to turn everyday words into an
// identifier with nothing in what was heard to say so ("fix login" is not the branch fix-login unless it had a number
// or a dot in it).
import { COMMON } from './common';
import { joinedOf, pieces, raws, sound, type Piece, type Raw } from './spoken';
import type { Entry, Kind } from './words';

/** The longest stretch looked at, in pieces ("gpt 6 . 2 sol" is five). */
const SPAN = 7;
/** Kinds whose single word may be given its capital ("codex" is Codex): names, not everyday words. */
const NAMES: ReadonlySet<Kind> = new Set(['own', 'agent', 'bot', 'model', 'machine']);

interface Form {
  e: Entry;
  /** Her own "sounds like": always sure. */
  said: boolean;
  plain: boolean;
}

export interface Matcher {
  exact: Map<string, Form>;
  alike: Map<string, Form>;
  size: number;
}

const everyday = (t: string) => COMMON.has(t) || /^\d+$/.test(t) || t === '.' || t.length === 1;

/** The maps a sentence is looked up in, made once for a list. */
export function matcher(entries: Entry[]): Matcher {
  const exact = new Map<string, Form>();
  const alike = new Map<string, Form>();
  for (const e of entries) {
    const ps = pieces(raws(e.word.replace(/[_/]/g, ' ')).map((r) => ({ ...r, kept: false }))).map((p) => p.t);
    const j = ps.join('');
    if (!j) continue;
    const plain = ps.every(everyday);
    // An identifier with separators (a branch, a file, a project like lumen-next) is matched only by what carries a
    // number or a dot, which everyday words said aloud do not: otherwise it is a hint and nothing more.
    const separated = /[-_/]|[a-z]\.[a-z]/i.test(e.word) && !NAMES.has(e.kind) && e.kind !== 'term' && e.kind !== 'own';
    const marked = ps.some((p) => /^\d+$/.test(p) || p === 'dot');
    const f: Form = { e, said: false, plain };
    if (!separated || marked) {
      if (!exact.has(j)) exact.set(j, f);
      // A sound-alike only for a name of four letters or more that is not an everyday word, and never an identifier.
      const s = sound(j);
      if (!plain && !separated && s.replace(/[\d.]/g, '').length >= 4 && !alike.has(s)) alike.set(s, f);
    }
    for (const said of e.sounds ?? []) {
      const k = joinedOf(said);
      if (k) exact.set(k, { e, said: true, plain: false });
    }
  }
  return { exact, alike, size: entries.length };
}

/** Whether pieces i..j cover whole words, none of them kept, without crossing a stop. */
function whole(ps: Piece[], rs: Raw[], i: number, j: number): boolean {
  if (!ps[i].starts || !ps[j].ends) return false;
  for (let k = ps[i].a; k <= ps[j].b; k++) {
    if (rs[k].kept) return false;
    if (k < ps[j].b && rs[k].stop) return false;
  }
  return true;
}

/** The text with the dictionary's spelling where it is sure; the same text where it is not. */
export function correct(text: string, m: Matcher): string {
  if (!m.size || !text.trim()) return text;
  const rs = raws(text);
  const ps = pieces(rs);
  const swaps: { at: number; end: number; word: string }[] = [];
  let i = 0;
  while (i < ps.length) {
    let took = 0;
    for (let n = Math.min(SPAN, ps.length - i); n >= 1 && !took; n--) {
      const j = i + n - 1;
      if (!whole(ps, rs, i, j)) continue;
      const window = ps.slice(i, j + 1);
      const joined = window.map((p) => p.t).join('');
      const at = rs[ps[i].a].at;
      const end = rs[ps[j].b].end;
      const heard = text.slice(at, end);
      let f = m.exact.get(joined);
      if (!f && !window.every((p) => everyday(p.t))) {
        // Its sound keeps digits as they are, so a sound-alike never changes a number.
        f = m.alike.get(sound(joined));
      }
      if (!f) continue;
      const word = f.e.word;
      if (word === heard) {
        took = n;
        break;
      }
      const caseOnly = word.toLowerCase() === heard.toLowerCase();
      if (caseOnly && !f.said && (f.plain || !NAMES.has(f.e.kind))) continue;
      swaps.push({ at, end, word });
      took = n;
    }
    i += took || 1;
  }
  let out = text;
  for (const s of swaps.reverse()) out = out.slice(0, s.at) + s.word + out.slice(s.end);
  return out;
}
