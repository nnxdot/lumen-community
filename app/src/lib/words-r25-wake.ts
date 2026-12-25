// R25-WAKE.md (round 25, lane wake): a helper's news told to the thread's agent by Lumen, and a thread that waits on its
// helpers after its turn ended.
import type { HelperOutcome } from './protocol/types';

export const WWK = {
  /** After a helper's name on the notice line. */
  outcome: (o: HelperOutcome) => ({ finished: 'finished', failed: 'failed', stopped: 'stopped', waiting: 'waits for you' })[o] ?? 'finished',
  /** "on workpc", for an agent started on another computer. */
  on: (computer: string) => `on ${computer}`,
  /** The end of the notice line: who was told. */
  batch: (n: number) => `${n} helper updates`,
  told: (agent: string) => `told ${agent}`,
  /** At the end of the last reply while the thread's helpers work after its turn ended. */
  waiting: (n: number) => (n === 1 ? 'Waiting on its helper' : n > 1 ? `Waiting on ${n} helpers` : 'Waiting on its helpers'),
  /** What follows: the agent hears of each by itself. */
  waitingMore: (agent: string) => `${agent} hears when each ends`,
};
