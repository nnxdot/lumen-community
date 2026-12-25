// A line's coloured pieces cut where the parts of a word diff begin and end (POLISH.md 3 with 31), so the words that
// changed can be marked with the code's colours kept inside. Small and outside highlight.ts: a diff uses it before the
// highlighter has landed too.
import type { Tok } from './highlight';

export function splitTokens(all: readonly Tok[], parts: readonly { t: string; m?: boolean }[]): { m: boolean; toks: Tok[] }[] {
  const out: { m: boolean; toks: Tok[] }[] = [];
  let ti = 0,
    off = 0;
  for (const p of parts) {
    const mine: Tok[] = [];
    let need = p.t.length;
    while (need > 0 && ti < all.length) {
      const t = all[ti];
      const take = Math.min(need, t.v.length - off);
      mine.push({ k: t.k, v: t.v.slice(off, off + take) });
      need -= take;
      off += take;
      if (off >= t.v.length) {
        ti++;
        off = 0;
      }
    }
    out.push({ m: !!p.m, toks: mine });
  }
  return out;
}
