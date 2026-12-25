// How a call knows she has finished (round 9, lane voice, PLATFORM-21): no model and nothing downloaded, the words
// themselves. After the last word heard changes, the call waits: briefly when what she said ends like a sentence, a
// little longer when it does not, and longest when it ends on a word that leads on ("and", "so", "um"). Today's Lumen
// used the Smart Turn model on the device; this build has no model to download, so it goes by the words.

const LEADS_ON = new Set(['and', 'but', 'or', 'so', 'because', 'um', 'uh', 'er', 'erm', 'like', 'the', 'a', 'an', 'to', 'of', 'in', 'on', 'for', 'with', 'then', 'if', 'that', 'which', 'my', 'your', 'is', 'are', 'was', 'can', 'could', 'would', 'should', 'please', 'also', 'maybe', 'about', 'what', 'when', 'where', 'why', 'how']);

export const PAUSE = { sentence: 700, plain: 1200, leadsOn: 2200 } as const;

/** How long after the last change in what she said the turn is hers no longer, in ms; Infinity when nothing is said. */
export function pauseFor(said: string): number {
  const t = said.trim();
  if (!t) return Infinity;
  if (/[.?!]["')\]]*$/.test(t)) return PAUSE.sentence;
  const last = t.toLowerCase().match(/([\p{L}']+)[^\p{L}']*$/u)?.[1] ?? '';
  if (/[,;:]$/.test(t) || LEADS_ON.has(last)) return PAUSE.leadsOn;
  return PAUSE.plain;
}

const words = (s: string) => s.toLowerCase().match(/[\p{L}\p{N}']+/gu) ?? [];

/** What was heard while the bot spoke is its own voice coming back, not hers: every word of it is in what is being
 *  said. (A device's echo cancelling is the real answer; this is for one that has none.) */
export function isEcho(heard: string, speaking: string): boolean {
  const h = words(heard);
  if (!h.length) return true;
  const s = new Set(words(speaking));
  return h.every((w) => s.has(w));
}

/** Enough of hers to stop the bot: two words, or one of four letters or more, that are not an echo. */
export function interrupts(heard: string, speaking: string): boolean {
  const h = words(heard);
  if (!h.length || isEcho(heard, speaking)) return false;
  return h.length >= 2 || (h[0]?.length ?? 0) >= 4;
}

/** Dictated words placed at the caret: a space between them and what is there, where one is needed. */
export function place(before: string, said: string, after: string): { text: string; caret: number } {
  const s = said.trim();
  if (!s) return { text: before + after, caret: before.length };
  const lead = before && !/\s$/.test(before) ? ' ' : '';
  const tail = after && !/^[\s.,;:!?)]/.test(after) ? ' ' : '';
  const text = before + lead + s + tail + after;
  return { text, caret: before.length + lead.length + s.length };
}

/** Settled stretches and the one being heard, as one run of words. */
export function joined(settled: string[], live: string): string {
  return [...settled, live].reduce((out, phrase) => {
    if (!phrase.trim()) return out;
    const gap = !out ? '' : phrase.startsWith('\n\n') ? '\n\n' : ' ';
    return out + gap + phrase.trim();
  }, '');
}
