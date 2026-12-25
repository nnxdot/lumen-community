// Round 26 (lane review, Sam's 57): how wide a file's code is, in the mono font's advances (CSS `ch`), so its lines
// can scroll sideways together. Worked out from the lines loaded, not from the rows drawn: the list is windowed, and a
// width read from the rows in view would jump as rows mount.
import type { DiffLine } from '../protocol/types';

/** The browser's own tab stop (the diff's code sets no tab-size). */
export const TAB = 8;

/** A character drawn two advances wide in a mono font: East Asian wide and full-width forms, and emoji. */
export function wide(cp: number): boolean {
  return (
    (cp >= 0x1100 && cp <= 0x115f) ||
    (cp >= 0x2e80 && cp <= 0x303e) ||
    (cp >= 0x3041 && cp <= 0x33ff) ||
    (cp >= 0x3400 && cp <= 0x4dbf) ||
    (cp >= 0x4e00 && cp <= 0x9fff) ||
    (cp >= 0xa000 && cp <= 0xa4cf) ||
    (cp >= 0xac00 && cp <= 0xd7a3) ||
    (cp >= 0xf900 && cp <= 0xfaff) ||
    (cp >= 0xfe30 && cp <= 0xfe4f) ||
    (cp >= 0xff00 && cp <= 0xff60) ||
    (cp >= 0xffe0 && cp <= 0xffe6) ||
    (cp >= 0x1f300 && cp <= 0x1faff) ||
    (cp >= 0x20000 && cp <= 0x3fffd)
  );
}
/** A mark that takes no advance of its own: combining marks, zero-width joiners and variation selectors. */
const none = (cp: number) => (cp >= 0x300 && cp <= 0x36f) || cp === 0x200b || cp === 0x200c || cp === 0x200d || (cp >= 0xfe00 && cp <= 0xfe0f);

/** One line's width in advances: a tab runs to the next stop, a wide character counts two. */
export function cols(text: string, tab = TAB): number {
  let n = 0;
  const len = text.length;
  for (let i = 0; i < len; i++) {
    const cc = text.charCodeAt(i);
    if (cc !== 9 && cc < 0x300) {
      n++;
      continue;
    }
    if (cc === 9) {
      n += tab - (n % tab);
      continue;
    }
    let cp = cc;
    if (cc >= 0xd800 && cc <= 0xdbff && i + 1 < len) {
      const lo = text.charCodeAt(i + 1);
      if (lo >= 0xdc00 && lo <= 0xdfff) {
        cp = ((cc - 0xd800) << 10) + (lo - 0xdc00) + 0x10000;
        i++;
      }
    }
    if (none(cp)) continue;
    n += wide(cp) ? 2 : 1;
  }
  return n;
}

/** The longest code line of a file's loaded lines, in advances. A hunk's head is not code: it never scrolls. */
export function longest(lines: readonly Pick<DiffLine, 'kind' | 'text'>[]): number {
  let m = 0;
  for (const l of lines) if (l.kind !== 'hunk') m = Math.max(m, cols(l.text));
  return m;
}
