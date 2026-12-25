// The words of a search marked where they are in a line (each word as a prefix, as the engine matches them).
export type Mark = { t: string; on: boolean };
const esc = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
export function marked(text: string, words: string[]): Mark[] {
  const ws = words.filter((w) => w.length > 0);
  if (!ws.length || !text) return [{ t: text, on: false }];
  // Where a word starts, as the engine matches each word as a prefix.
  const re = new RegExp('(?<![\\p{L}\\p{N}])(' + ws.sort((a, b) => b.length - a.length).map(esc).join('|') + ')', 'giu');
  const out: Mark[] = [];
  let at = 0;
  for (const m of text.matchAll(re)) {
    if (m.index! > at) out.push({ t: text.slice(at, m.index), on: false });
    out.push({ t: m[0], on: true });
    at = m.index! + m[0].length;
  }
  if (at < text.length) out.push({ t: text.slice(at), on: false });
  return out;
}
