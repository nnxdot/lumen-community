// Round 13 (lane phone, 7): the message box's row of keys on a phone and the Fold, fitted to its width. The model's
// key showed its words cut to a stump ("Cla") or, with no room, shrank under its own mark and chevron (the mark in a
// clipped circle, the chevron outside it). As on a computer beside Preview (turn.css, p6): when the model's words do
// not fit whole, the access key folds to its icon first; when they still cannot show at least a word, they go, and the
// key is its mark and its chevron, whole. Words cut short keep at least 40 px and 60% of themselves, or they go.
// Round 15: between the two, the effort key's word goes (data-fit "eff"); its bars and chevron stay.
// Measured when the row's width or what is in it changes, never per frame.
const enough = (room: number, full: number) => room >= Math.min(full, Math.max(40, full * 0.6));

export function fitRow(node: HTMLElement) {
  if (!node.closest('.ph')) return;
  let frame = 0;
  const fit = () => {
    frame = 0;
    if (!node.isConnected) return;
    const words = node.querySelector<HTMLElement>('.mdl .mdlt');
    const acc = !!node.querySelector('.accm');
    // Round 15 (lane keys): the effort key's word goes after the access key's (its bars stay), before the model's.
    // Round 17 (lane compose): effort is inside the model's key again (its word, .mdeff), folded at the same step.
    const eff = !!node.querySelector('.effk, .agm .mdeff');
    const set = (v: string) => (v ? node.setAttribute('data-fit', v) : node.removeAttribute('data-fit'));
    // Past the row's end: its last key's edge (not scrollWidth, which counts the keys' larger hit boxes).
    const over = () => {
      const end = node.getBoundingClientRect().right - parseFloat(getComputedStyle(node).paddingRight || '0');
      let m = -Infinity;
      for (const k of node.children) {
        const b = k.getBoundingClientRect();
        if (b.width) m = Math.max(m, b.right);
      }
      return m > end + 0.5;
    };
    const cut = () => !!words && words.scrollWidth > words.clientWidth + 1;
    const room = () => (words ? words.clientWidth : 0);
    watch(words);
    set('');
    // Each fold in turn (the access key to its icon, then the effort's word); the model's words are cut only once the
    // last has been tried, and go when even then they can't show at least a word.
    const steps = [acc && 'acc', eff && 'eff'].filter((x): x is string => !!x);
    const on: string[] = [];
    for (let i = 0; i <= steps.length; i++) {
      if (i) set((on.push(steps[i - 1]), on.join(' ')));
      if (!words) {
        if (!over()) return;
        continue;
      }
      if (!over() && (!cut() || (i === steps.length && enough(room(), words.scrollWidth)))) return;
    }
    if (words) set([...on, 'words'].join(' '));
  };
  const soon = () => {
    if (!frame) frame = requestAnimationFrame(fit);
  };
  const ro = new ResizeObserver(soon);
  ro.observe(node);
  // The row's keys and the model's words too: a key beside it that grows (the access level's words, Stop) narrows the
  // model's key without the row changing size. Each watched once (watching one again would report it again).
  const seen = new WeakSet<Element>();
  const watch = (words: HTMLElement | null) => {
    for (const k of [...node.children, ...(words ? [words] : [])]) {
      if (seen.has(k)) continue;
      seen.add(k);
      ro.observe(k);
    }
  };
  // What is in the row: Stop and Send come and go, the access level and the model change their words.
  const mo = new MutationObserver(soon);
  mo.observe(node, { childList: true, subtree: true, characterData: true });
  soon();
  // A font that arrives later widens the words without changing the row's size: fitted again when one has loaded.
  const fonts = document.fonts;
  void fonts?.ready.then(soon);
  fonts?.addEventListener?.('loadingdone', soon);
  return {
    destroy() {
      fonts?.removeEventListener?.('loadingdone', soon);
      ro.disconnect();
      mo.disconnect();
      cancelAnimationFrame(frame);
    },
  };
}
