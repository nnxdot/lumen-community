// The words of a turn's helpers (HELPERS.md) that the first screen's code needs: a step that opens to its own change,
// and what the working pill's Now says of a turn that only waits or has gone quiet. The rest is words-steps.ts, which
// loads with the conversation.
import type { WaitingOn } from './protocol/types';
import { n0 } from './words';

const plural = (n: number, one: string) => `${n0(n)} ${n === 1 ? one : one + 's'}`;

export const WSO = {
  showChange: (path: string) => `Show the change to ${path}`,
  hideChange: (path: string) => `Hide the change to ${path}`,
  waiting: (w: WaitingOn) => {
    const a = w.agents ?? 0;
    if (a) return `Waiting on ${plural(a, 'sub-agent')}`;
    if (w.commands) return w.what ? `Waiting on ${w.what}` : `Waiting on ${plural(w.commands, 'command')}`;
    if (w.watches) return w.what ? `Watching ${w.what}` : 'Watching';
    return 'Waiting';
  },
  /** AGENTS-31: a quiet turn. */
  quiet: (minutes: number) => `Quiet for ${minutes >= 120 && minutes % 60 === 0 ? `${minutes / 60} hours` : plural(minutes, 'minute')}. Stop it if it seems stuck.`,
};
