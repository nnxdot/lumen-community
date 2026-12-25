// Round 29 (lane phone, Sam's 141: "the whole thread is laggy"). A reply is cut into its parts again for every piece
// that streams into it (steps/parts.ts). Each part came out a new object, so every part of a long reply (each group
// of steps with its words and its live line) was drawn again for each piece, where only the last one had changed.
// The parts that are the same as the ones drawn are those very objects again; nothing changed is drawn again.
import type { ReplyPart } from '../steps/parts';

function samePart(a: ReplyPart, b: ReplyPart): boolean {
  if (a.k !== b.k || a.key !== b.key) return false;
  if (a.k === 'result') return b.k === 'result' && a.result.step === b.result.step && a.result.agentId === b.result.agentId;
  if (a.k === 'text') return b.k === 'text' && a.text === b.text && a.last === b.last;
  if (a.k === 'steps') {
    if (b.k !== 'steps' || a.last !== b.last || a.steps.length !== b.steps.length) return false;
    // A step is the same object while the thread keeps it; its fields change in place and are drawn where read.
    for (let i = 0; i < a.steps.length; i++) if (a.steps[i] !== b.steps[i]) return false;
    return true;
  }
  return true;
}

/** `next` with each part that is the same as one in `prev` given as that one; `prev` itself when nothing changed. */
export function keepParts(prev: ReplyPart[] | null, next: ReplyPart[] | null): ReplyPart[] | null {
  if (!prev || !next) return next;
  const by = new Map(prev.map((p) => [p.key, p]));
  let all = prev.length === next.length;
  const out = next.map((n, i) => {
    const o = by.get(n.key);
    const k = o && samePart(o, n) ? o : n;
    if (k !== prev[i]) all = false;
    return k;
  });
  return all ? prev : out;
}
