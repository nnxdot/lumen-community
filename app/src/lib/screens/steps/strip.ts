// Round 24 (lane reply, Sam's 15, design B of drawings/subagent-card.html): the sub-agents strip's words, apart from
// its drawing so they are tested alone. One line per helper: its state, its job, then its answer or what it does now,
// cut to the line; opened, "Asked: <the job>", the answer once in full and its steps folded.
import type { Step } from '../../protocol/types';
import { helperName } from '../../words-steps';
import { firstLetterUpper, stepCounts } from '../../words';
import { WS27 } from '../../words-r27-steer';
import { WR24 } from '../../words-r24-reply';
import { cleanHandBack, plainLine, stepLine } from './stepline';
import { thoughtLine } from './thought';
import { firstLine, type SubAgent } from './subagents';

export type Tone = 'run' | 'ok' | 'bad' | 'stop' | 'asks';

/** How each helper stands, for the head: done, working, waiting for her, failed, stopped. */
export function stripTally(agents: readonly SubAgent[], waits: (s: Step) => boolean = () => false) {
  const t = { done: 0, working: 0, waits: 0, failed: 0, stopped: 0 };
  for (const a of agents) {
    const s = a.step;
    if (waits(s)) t.waits++;
    else if (s.state === 'running') t.working++;
    else if (s.state === 'ok') t.done++;
    else if (s.state === 'failed') t.failed++;
    else t.stopped++;
  }
  return t;
}

/** Its state as the strip draws it (its icon, its segment). */
export function toneOf(s: Step, waits = false): Tone {
  if (waits) return 'asks';
  return s.state === 'running' ? 'run' : s.state === 'ok' ? 'ok' : s.state === 'failed' ? 'bad' : 'stop';
}

/** The job it was given, whole: its task, or its name where it has none. */
export function jobOf(s: Step): string {
  return s.detail?.trim() || helperName(s);
}

/** What it found, without the wrapper its agent handed it back in. */
export const answerOf = (s: Step) => cleanHandBack(s.answer).text;

/**
 * The line's second half: what it does now, what it found, or why it stopped, in one line. `asks`: what it waits on
 * her for (a helper Lumen started), when it waits.
 */
export function saidOf(a: SubAgent, asks?: string): string {
  const s = a.step;
  if (asks !== undefined) return asks ? `${WR24.waits}: ${asks}` : WR24.waits;
  if (s.state === 'running') {
    const now = a.kids.findLast((k) => k.state === 'running') ?? a.kids.at(-1);
    if (!now) return WR24.starting;
    const w = stepLine(now);
    return [w.verb, w.obj].filter(Boolean).join(' ');
  }
  if (s.state === 'ok') return plainLine(firstLine(answerOf(s)));
  if (s.state === 'failed') {
    const why = firstLine(s.answer ? answerOf(s) : s.why);
    return why ? `${WR24.failed}: ${plainLine(why)}` : WR24.failed;
  }
  const why = firstLine(s.why);
  return why ? `${WR24.stopped}: ${why}` : WR24.stopped;
}

/** Its steps, folded: one thought reads as the thought does ("Thought for 1s"), more as their counts. */
export function foldWords(kids: readonly Step[]): string {
  if (!kids.length) return WR24.noSteps;
  if (kids.every((k) => k.kind === 'think')) return kids.length === 1 ? thoughtLine(kids[0]).verb : WR24.steps(kids.length);
  const c = stepCounts(kids as Step[]);
  return c ? firstLetterUpper(c) : WR24.steps(kids.length);
}

// A steer lives in the owner's reply, not in the helper's own tool stream.
export function panelActivity(row: SubAgent, asks: string | undefined, told: Step | undefined, reply?: string) {
  if (asks !== undefined || row.step.state !== 'running') return saidOf(row, asks);
  const last = row.kids.at(-1);
  if (told?.detail && (!last || told.startedAt >= last.startedAt)) {
    return WS27.toldName(told.title || helperName(row.step), firstLine(told.detail));
  }
  if (last) return saidOf(row);
  return plainLine(firstLine(reply ?? '')) || WR24.starting;
}
