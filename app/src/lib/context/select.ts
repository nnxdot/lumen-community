// Round 18 (lane thread): Select text, from a message's menu by a finger. A finger held on a message opens its menu
// (press.ts), so the message's words become the system's to select only now: the word under the finger is selected
// and the system's handles take it from there. The message stays the system's (`data-selecting`) until a finger goes
// down outside it.
import type { Opening } from './open.svelte';

/** Where in the words the finger was, read when the menu is made (before its sheet covers the place). */
export function caretAt(at: Opening): Range | null {
  const doc = document as Document & { caretRangeFromPoint?: (x: number, y: number) => Range | null; caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null };
  if (doc.caretRangeFromPoint) return doc.caretRangeFromPoint(at.x, at.y);
  const c = doc.caretPositionFromPoint?.(at.x, at.y);
  if (!c) return null;
  const r = document.createRange();
  r.setStart(c.offsetNode, c.offset);
  return r;
}

export function selectText(at: Opening, r: Range | null) {
  const el = at.el;
  if (!el.isConnected) return;
  el.dataset.selecting = '1';
  const s = getSelection();
  const words = el.querySelector('.bub, .md') ?? el;
  if (s) {
    s.removeAllRanges();
    if (r && r.startContainer.isConnected && words.contains(r.startContainer)) {
      s.addRange(r);
      const m = s as Selection & { modify?: (a: string, d: string, g: string) => void };
      m.modify?.('move', 'backward', 'word');
      m.modify?.('extend', 'forward', 'word');
    }
    // Nothing under the finger (between paragraphs, on a card): all of its words.
    if (s.isCollapsed || !s.rangeCount) {
      const all = document.createRange();
      all.selectNodeContents(words);
      s.removeAllRanges();
      s.addRange(all);
    }
  }
  const end = (e: PointerEvent) => {
    if (el.contains(e.target as Node)) return;
    delete el.dataset.selecting;
    removeEventListener('pointerdown', end, true);
  };
  addEventListener('pointerdown', end, true);
}
