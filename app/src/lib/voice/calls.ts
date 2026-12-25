// A call in a bot's chat (round 9, lane voice; BOTS.md, "Talking with a bot out loud"): what was said in it is the
// conversation's own entries from the call line's `since` to the line itself. The chat folds them into that one line
// ("When you hang up, the call lands in the chat as one entry with what was said").
import type { Entry } from '../protocol/types';

type Span = [from: number, to: number];

/** The calls in a conversation, as the times they span. */
export function callSpans(all: Entry[]): Span[] {
  const s: Span[] = [];
  for (const e of all) if (e.type === 'notice' && e.bot?.kind === 'call' && typeof e.bot.since === 'number') s.push([e.bot.since, e.at]);
  return s;
}

/** An entry said in a call, shown inside its line rather than on its own. */
export function inCall(e: Entry, spans: Span[]): boolean {
  if (!spans.length || (e.type !== 'user' && e.type !== 'agent' && !(e.type === 'notice' && e.bot && (e.bot.kind === 'parts' || e.bot.kind === 'working')))) return false;
  return spans.some(([a, z]) => e.at >= a && e.at < z);
}

/** What was said in one call: her words and the bot's, in order. */
export function saidIn(all: Entry[], since: number, at: number): { who: 'me' | 'bot'; text: string; id: string }[] {
  const out: { who: 'me' | 'bot'; text: string; id: string }[] = [];
  for (const e of all) {
    if (e.at < since || e.at >= at) continue;
    if (e.type === 'user' && e.text.trim()) out.push({ who: 'me', text: e.text, id: e.id });
    else if (e.type === 'agent' && e.text.trim()) out.push({ who: 'bot', text: e.text, id: e.id });
  }
  return out;
}

/** A call follows the accepted user message in conversation order. Device
 * clocks can differ. Another sender's message always ends the search. */
export class CallTurn {
  private before: Set<string>;
  private anchor?: string;
  constructor(entries: Entry[], private text: string) {
    this.before = new Set(entries.map(e => e.id));
  }

  answer(entries: Entry[]) {
    if (!this.anchor) {
      this.anchor = entries.find(e => e.type === 'user' && !e.via && !this.before.has(e.id)
        && e.text.trim() === this.text.trim())?.id;
    }
    if (!this.anchor) return;
    const start = entries.findIndex(e => e.id === this.anchor);
    if (start < 0) return;
    let answer;
    let continued = false;
    for (let i = start + 1; i < entries.length; i++) {
      const e = entries[i];
      if (e.type === 'user') {
        // A question answered on the card splits this same run around the answer.
        if (!answer?.goesOn || continued || e.via) break;
        continued = true;
      }
      if (e.type === 'agent') {
        // A quick answer can finish empty and hand the same message to a full job.
        if (answer && !answer.goesOn && (answer.state !== 'done' || answer.text.trim())) break;
        continued = false;
        answer = e;
      }
    }
    return answer;
  }
}

/** A local extract, without asking an agent to process a second copy of a private call. */
export function highlights(lines: ReturnType<typeof saidIn>) {
  const answers = lines.filter(l=>l.who==='bot');
  const sentence = (s:string) => s.trim().split(/(?<=[.?!])\s+|\n/)[0].slice(0,220);
  const first = lines.find(l=>l.who==='me');
  const next = answers.flatMap(l=>l.text.split(/\n|(?<=[.?!])\s+/))
    .map(t=>t.replace(/^(?:[-*•]|\d+[.)])\s*/,'').trim())
    .filter(t=>/^(?:next\b|to[- ]?do\b|action item|please |you (?:can|should|need)|remember to |try |follow up |check |run |verify )/i.test(t));
  return {topic:first && sentence(first.text), outcome:answers.length ? sentence(answers.at(-1)!.text) : '',
    actions:[...new Set(next.map(sentence))].slice(-4)};
}
