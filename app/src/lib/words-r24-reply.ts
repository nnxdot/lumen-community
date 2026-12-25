// Round 24, lane reply: the words of a reply drawn in order (its step groups), the sub-agents strip (design B) and
// the jump tab.
import { n0 } from './words';

const plural = (n: number, one: string, many = one + 's') => `${n0(n)} ${n === 1 ? one : many}`;

export const WR24 = {
  /** The strip's head: how many and how each stands ("1 done · 1 working · 1 failed"). */
  count: (n: number) => plural(n, 'sub-agent'),
  states: (t: { done: number; working: number; waits: number; failed: number; stopped: number }) =>
    [t.done && `${n0(t.done)} done`, t.working && `${n0(t.working)} working`, t.waits && `${n0(t.waits)} waiting for you`, t.failed && `${n0(t.failed)} failed`, t.stopped && `${n0(t.stopped)} stopped`]
      .filter(Boolean)
      .join(' · '),
  failed: 'failed',
  stopped: 'stopped',
  starting: 'starting',
  waits: 'waiting for you',
  /** Opened: the job in full. */
  asked: (job: string) => `Asked: ${job}`,
  /** Its steps, folded, where they are more than one thought. */
  steps: (n: number) => plural(n, 'step'),
  noSteps: 'No steps yet',
  open: 'Open',
  stop: 'Stop',
  openName: (name: string) => `Show ${name}`,
  closeName: (name: string) => `Hide ${name}`,
  /** A step group's fold when it holds nothing the counts name (thoughts, tools). */
  group: (n: number) => plural(n, 'step'),
  newMessages: (n: number) => plural(n, 'new message'),
  toEnd: 'Jump to latest',
};
