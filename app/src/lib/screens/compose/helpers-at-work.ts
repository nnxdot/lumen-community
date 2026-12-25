// r24-steer: how many of the agent's own helpers work in the thread's live reply (its sub-agents in the foreground or
// the background, commands it left running, watches, helpers Lumen started beside it), as the engine counts them
// (`helpers::live`): a step of the reply's that is running, not a sub-agent's own step, and an agent or in the
// background. A message sent while any works goes to the main agent at once (engine `queue::takes_now`).
import { finishedSide } from '../steps/helper-wait';
import type { Entry, WaitingOn, ThreadShell } from '../../protocol/types';
import { WST } from '../../words-steer';
import { WS24 } from '../../words-r24-steer';
import { WC } from '../../words-compose';

export function helpersAtWork(entries: readonly Entry[] | undefined, waitingOn?: WaitingOn, sides: readonly ThreadShell[] = []): number {
  let n = 0;
  // The live reply's last part: what still works goes on in it when her words split the reply (engine
  // `words_into_reply`), so the parts above it hold none.
  const list = entries ?? [];
  for (let i = list.length - 1; i >= 0; i--) {
    const e = list[i];
    if (e.type !== 'agent') continue;
    if (e.state === 'working') for (const s of e.steps) if (!s.parent && s.state === 'running' && (s.kind === 'agent' || s.background) && !finishedSide(s, sides)) n++;
    break;
  }
  const waiting = (waitingOn?.agents ?? 0) + (waitingOn?.commands ?? 0) + (waitingOn?.watches ?? 0);
  return Math.max(n, waiting);
}

/** The line under a working thread's box on a computer: what a message sent now will do. `tell`: the agent can be
 *  told while it works. */
export function whenSent(o: { agent: string; tell: boolean; midReply?: boolean; helpers: number; waitingAgents: number; mac: boolean }): string {
  // r27-steer (97): `tell` is the steer key's (every agent with `steer-all`); a plain send goes in now beside its
  // helpers only where the agent itself takes words mid-reply (`midReply`, as `tell` before r27).
  const mid = o.midReply ?? o.tell;
  if (o.helpers > 0) return mid ? WS24.toAgentNow(o.agent) : o.tell ? WST.queuedOrNow(o.mac) : WS24.queuedHelpers(o.agent);
  if (o.waitingAgents && mid) return WST.toAgentNow(o.agent);
  return o.tell ? WST.queuedOrNow(o.mac) : WC.queueEnd;
}
