// Round 18 (github): a long README read and drawn a piece at a time (2,000 lines read and drawn at once held the screen
// 60 to 70 ms). It is cut only before a heading outside code, into pieces of about `most` lines; a README with link
// definitions (`[x]: https://…`) or footnotes stays whole, since each of those is found across the whole text.
const FENCE = /^ {0,3}(```|~~~)/;

export function pieces(md: string, most = 120): string[] {
  if (/^ {0,3}\[[^\]\n]+\]:/m.test(md)) return [md];
  const lines = md.split('\n');
  const out: string[] = [];
  let at = 0;
  let fence: string | null = null;
  for (let i = 0; i < lines.length; i++) {
    const l = lines[i];
    const f = FENCE.exec(l);
    if (fence === null && f) fence = f[1];
    else if (fence !== null && f && l.trim().startsWith(fence) && !l.trim().slice(3).trim()) fence = null;
    else if (fence === null && i - at >= most && /^ {0,3}#{1,6}\s/.test(l) && /^\s*$/.test(lines[i - 1] ?? '')) {
      out.push(lines.slice(at, i).join('\n'));
      at = i;
    }
  }
  out.push(lines.slice(at).join('\n'));
  return out;
}
