// Round 24 (lane reply, Sam's 3): a reply drawn in the order it happened. The engine records, for each step it adds
// to a reply, how much of the reply's words came before it (`Step.textAt`, UTF-16 units: a string's own length here),
// and where the plan first came (`AgentEntry.planAt`). The reply is cut at those places into parts: words, a group of
// the steps that came next, the sub-agents strip where the first one began, the cards of agents started on her other
// computers where the first began, the plan where it began, then more words. A reply that carries no place at all
// (one kept before round 24) has no parts: it is drawn as it was.
import type { HelperResult } from '../thread/parts';
import { agentKind } from '../../agent-colour';
import { replyText } from './reply-text';
import type { NoticeEntry, Step } from '../../protocol/types';
import { withoutAgents } from './subagents';

export type ReplyPart =
  | { k: 'text'; key: string; text: string; last: boolean }
  | { k: 'steps'; key: string; steps: Step[]; last: boolean }
  | { k: 'result'; key: string; result: HelperResult }
  | { k: 'receipt'; key: string; notice: NoticeEntry }
  | { k: 'agents'; key: 'agents' }
  | { k: 'reach'; key: 'reach' }
  | { k: 'plan'; key: 'plan' };

/** Where a step falls: its own place, or (one with none in a reply that has some) the place of the step before it. */
type Mark = { at: number; i: number; what: 'step' | 'agents' | 'reach' | 'plan' | 'receipt' | 'result'; result?: HelperResult; step?: Step; notice?: NoticeEntry };

const isSub = (s: Step) => s.kind === 'agent' && !s.parent && !s.remote;

/** Where each fence mark (``` or ~~~ at a line's start) ends in the text, in order. Round 29 (lane phone, Sam's
 *  141): found once for a reply, where each of its places read all the words before it again (a long reply with a
 *  few hundred steps read its words a few hundred times for each piece that streamed). */
export function fenceEnds(text: string): number[] {
  if (text.indexOf('```') < 0 && text.indexOf('~~~') < 0) return [];
  const out: number[] = [];
  const re = /^[ \t]{0,3}(```|~~~)/gm;
  for (let m = re.exec(text); m; m = re.exec(text)) out.push(m.index + m[0].length);
  return out;
}

/** A place moved off the second half of a character that takes two UTF-16 units, and out of an open code fence
 *  (a cut inside one would draw the code's two halves as words). `ends`: the text's fenceEnds, when known. */
export function safeCut(text: string, at: number, ends: readonly number[] = fenceEnds(text)): number {
  let n = Math.max(0, Math.min(text.length, Math.floor(at)));
  const c = text.charCodeAt(n - 1);
  if (n > 0 && n < text.length && c >= 0xd800 && c <= 0xdbff) n--;
  if (!ends.length) return n;
  // Fences opened before the place (``` or ~~~ at a line's start, whole before it): an odd count means the place is
  // inside one; it moves to the end of the line that closes it, or to the end of the words while it is still open.
  let lo = 0,
    hi = ends.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (ends[mid] <= n) lo = mid + 1;
    else hi = mid;
  }
  if (lo % 2 === 1) {
    const rest = text.slice(n);
    const close = /^[ \t]{0,3}(```|~~~)[^\n]*(\n|$)/m.exec(rest);
    n = close ? n + close.index + close[0].length : text.length;
  }
  return n;
}

/**
 * The reply's parts in the order they happened, or null where it carries no place (drawn as before).
 * `text`: the reply's words as drawn (its trailing "Remember:" lines may be taken out while it streams).
 * `working`: the reply still streams: its last part is the one that grows.
 */
export function replyParts(text: string, steps: readonly Step[], plan: { has: boolean; at?: number } = { has: false }): ReplyPart[] | null {
  return drawReply(text, replyMarks(steps, plan));
}

/** Compute independently of the streaming text. The marks retain the live steps. */
export function replyMarks(steps: readonly Step[], plan: { has: boolean; at?: number }, receipts?: readonly NoticeEntry[], results?: readonly HelperResult[]): Mark[] | null {
  const top = steps.filter((s) => !s.parent);
  const known = top.some((s) => typeof s.textAt === 'number') || (plan.has && typeof plan.at === 'number');
  // An unpositioned legacy helper report belongs below the old-style reply.
  if (!known && !receipts?.length && !results?.some(r => r.step.resultAt)) return null;
  // The steps the reply's own list shows (spawn calls and reach starts are where their cards show).
  const listed = new Set(withoutAgents(steps).filter((s) => !s.parent).map((s) => s.id));
  const marks: Mark[] = [];
  let prev = 0;
  let agents = false,
    reach = false;
  top.forEach((s, i) => {
    const at = typeof s.textAt === 'number' && Number.isFinite(s.textAt) ? s.textAt : prev;
    prev = at;
    if (isSub(s)) {
      if (!agents) marks.push({ at, i, what: 'agents' });
      agents = true;
    } else if (s.kind === 'agent' && s.remote) {
      if (!reach) marks.push({ at, i, what: 'reach' });
      reach = true;
    } else if (listed.has(s.id)) marks.push({ at, i, what: 'step', step: s });
  });
  // A reach card started by a step the list hides (its computer_start_agent call) still has its card's place.
  if (!reach && top.some((s) => s.remote)) {
    const i = top.findIndex((s) => s.remote);
    marks.push({ at: top[i].textAt ?? prev, i, what: 'reach' });
  }
  // The plan where it began; one whose place is unknown comes after everything, as it did.
  if (plan.has) marks.push({ at: typeof plan.at === 'number' ? plan.at : Infinity, i: Infinity, what: 'plan' });
  for (const notice of receipts ?? []) {
    // Legacy receipts have no offset. Keep them at the start of their reply.
    const [at, count] = notice.contextAt ?? [0, 0];
    marks.push({ at, i: count - 0.5, what: 'receipt', notice });
  }
  for (const result of results ?? []) {
    const pos = result.step.resultAt;
    marks.push({ at: pos?.textAt ?? Infinity, i: pos ? pos.steps - 0.5 : Infinity, what: 'result', result });
  }
  // In the order they happened: by place, then by the order the engine added them (a step out of order, whose place
  // is before one added earlier, goes where its place says).
  marks.sort((a, b) => a.at - b.at || a.i - b.i);

  return marks;
}

// Codex separates messages with blank lines, but a tool can start before the
// last tokens of the current message arrive. Keep the recorded event order
// and finish the interrupted line before drawing the tool, even on replay.
function lineEnd(text: string, at: number): number {
  if (at <= 0 || at >= text.length || text[at - 1] === '\n') return at;
  const end = text.indexOf('\n', at);
  if (end < 0) return text.length;
  return text[end - 1] === '\r' ? end - 1 : end;
}

/** Recheck cuts on every text update, including when an unfinished fence closes. */
export function drawReply(text: string, marks: readonly Mark[] | null, streaming = false, agentId?: string): ReplyPart[] | null {
  if (!marks) return null;
  const codex = agentKind(agentId) === 'codex';
  const out: ReplyPart[] = [];
  const ends = fenceEnds(text);
  let from = 0;
  let group: Step[] | null = null;
  const flush = (atEnd = false) => {
    // Codex may omit a reasoning completion across a steer. Once it starts
    // speaking or doing something else that empty placeholder is no longer live.
    // Leave the event intact so a late summary still appears in its own place.
    if (codex && streaming && group) {
      group = group.filter((s, i, all) => s.kind !== 'think' || s.state !== 'running'
        || !!s.answer || !!s.detail || (atEnd && i === all.length - 1));
    }
    if (group?.length) out.push({ k: 'steps', key: 's:' + group[0].id, steps: group, last: false });
    group = null;
  };
  let previousAt: number | undefined;
  for (const m of marks) {
    // Marks already covered by a line or fence need no further scan.
    let cut = from;
    if (m.at > from && m.at !== previousAt) {
      const at = codex ? lineEnd(text, m.at) : m.at;
      cut = at === Infinity ? text.length : Math.max(from, safeCut(text, at, ends));
    }
    previousAt = m.at;
    const words = replyText(text.slice(from, cut), streaming && cut === text.length);
    if (words.trim()) {
      flush();
      out.push({ k: 'text', key: 't:' + from, text: words, last: false });
    }
    from = cut;
    if (m.what === 'step') (group ??= []).push(m.step!);
    else {
      flush();
      if (m.what === 'result' && m.result) out.push({ k: 'result', key: m.result.key, result: m.result });
      else if (m.what === 'receipt' && m.notice) out.push({ k: 'receipt', key: 'receipt:' + m.notice.id, notice: m.notice });
      else out.push({ k: m.what, key: m.what } as ReplyPart);
    }
  }
  const tail = replyText(text.slice(from), streaming);
  flush(!tail.trim());
  if (tail.trim()) out.push({ k: 'text', key: 't:' + from, text: tail, last: false });
  const end = out.at(-1);
  if (end && (end.k === 'text' || end.k === 'steps')) end.last = true;
  // The words of each part as written: a part's leading line breaks are the cut's, not the agent's.
  for (const p of out) if (p.k === 'text') p.text = p.text.replace(/^\s*\n/, '');
  return out;
}

/** Round 26 (item 4): a step group opens and folds only by her hand. While the turn works nothing opens or folds by
 *  itself (round 24 opened the newest group and folded it when the turn ended: the stream that opened by itself and
 *  the page that stepped up, NOTES.md "Item 4"). */
export function groupOpen(key: string, opened: (key: string) => boolean | undefined): boolean {
  return opened(key) ?? false;
}

/** The step a folded group shows as one live line under its fold while the turn works: what runs now. */
export function liveStep(steps: readonly Step[]): Step | undefined {
  // A finished foreground command must not bring an older background job back.
  const latest = steps.at(-1);
  return latest?.state === 'running' ? latest : undefined;
}

/** Round 26 (item 12): a group of one step is that step's own line, never a fold over the same words. */
export const lone = (steps: readonly Step[]) => steps.length === 1;
