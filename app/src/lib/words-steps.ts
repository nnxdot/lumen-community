// The words of a turn's helpers (HELPERS.md): its sub-agents' block, what a turn only waits on, a quiet turn that may
// be stuck, what the agent left running, the working pill's words for them, and an edit's own change in the turn.
import type { Step, WaitingOn } from './protocol/types';
import { n0 } from './words';
import { WSO } from './words-steps-open';

const plural = (n: number, one: string, many = one + 's') => `${n0(n)} ${n === 1 ? one : many}`;

export const WS = {
  subAgents: (n: number) => plural(n, 'sub-agent'),
  steps: (n: number) => plural(n, 'step'),
  /** "2 running · 1 done", from the parts that exist. */
  tally: (t: { running: number; done: number; failed: number; stopped: number }) =>
    [t.running && `${n0(t.running)} running`, t.done && `${n0(t.done)} done`, t.failed && `${n0(t.failed)} failed`, t.stopped && `${n0(t.stopped)} stopped`].filter(Boolean).join(' · '),
  subAgent: 'Sub-agent',
  done: 'Done',
  failed: 'Failed',
  stopped: 'Stopped',
  starting: 'Starting',
  now: 'now',
  noSteps: 'No steps yet.',
  earlier: (n: number) => `${plural(n, 'earlier step')} not shown`,
  found: 'What it found',
  open: (name: string) => `Show what ${name} did`,
  close: (name: string) => `Hide what ${name} did`,

  // What a turn only waits on (THREAD-19), in the turn and above the composer, and a quiet turn (AGENTS-31).
  waiting: WSO.waiting,
  quiet: WSO.quiet,
  stop: 'Stop',
  leftRunning: 'Running',
  leftWatching: 'Watching',
  leftList: 'What the agent left running',

  // The working pill (POLISH.md 71): what the agent does when it only waits or is quiet.
  pill: (agent: string, w: WaitingOn | undefined, quiet: boolean): string | null => {
    if (quiet) return `${agent} may be stuck`;
    if (!w) return null;
    if (w.agents) return `${agent} is running ${plural(w.agents, 'sub-agent')}`;
    if (w.commands) return w.what ? `${agent} is waiting on ${w.what}` : `${agent} is waiting on a command`;
    if (w.watches) return w.what ? `${agent} is watching ${w.what}` : `${agent} is watching`;
    return null;
  },

  /** The same on a phone's and a Fold's narrow pill, where the agent's mark stands for its name. */
  pillShort: (w: WaitingOn | undefined, quiet: boolean): string | null => {
    if (quiet) return 'May be stuck';
    if (!w) return null;
    if (w.agents) return `Running ${plural(w.agents, 'sub-agent')}`;
    if (w.commands) return w.what ? `Waiting on ${w.what}` : 'Waiting on a command';
    if (w.watches) return w.what ? `Watching ${w.what}` : 'Watching';
    return null;
  },

  // An edit's own change (THREAD-02).
  askAbout: 'Ask about this',
  fixThis: 'Fix this',
  openInChanges: 'Open in Changes',
  showAll: (n: number) => `Show all ${plural(n, 'line')}`,
  notKept: (n: number) => `${plural(n, 'more line')} not kept here`,
  fixPrefix: 'Fix this:',
  /** The quote Ask About This and Fix This put in the composer. */
  quote: (path: string, from: number | undefined, to: number | undefined) =>
    from === undefined ? `In ${path}:` : from === to ? `In ${path}, line ${n0(from)}:` : `In ${path}, lines ${n0(from)} to ${n0(to ?? from)}:`,
};

/** A helper's name as the person reads it: its type (Explore), else "Sub-agent". */
export function helperName(s: Step): string {
  const t = s.title?.trim();
  return !t || t === 'Agent' || t === 'Task' ? WS.subAgent : t;
}
