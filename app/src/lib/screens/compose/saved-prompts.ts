/** Keep the literal template in the draft. Selecting a slot never executes or interpolates it. */
export const slots = /\{\{([^{}\r\n]+)\}\}/g;
export function promptRange(text: string, start: number): [number, number] {
  const first = text.matchAll(slots).next().value;
  const pos = start + (first?.index ?? text.length);
  return [pos, pos + (first?.[0].length ?? 0)];
}

export function promptParts(text: string) {
  const parts: { value: string; slot: boolean }[] = [];
  let pos = 0;
  for (const match of text.matchAll(slots)) {
    if (match.index > pos) parts.push({ value: text.slice(pos, match.index), slot: false });
    parts.push({ value: match[1], slot: true });
    pos = match.index + match[0].length;
  }
  if (pos < text.length) parts.push({ value: text.slice(pos), slot: false });
  return parts;
}
