// Item 99 (her pick B): the one quiet line at the end of a reply that ended on the agent's usage limit
// (LimitLine.svelte), and R, which goes on only once the agent is back (keys.ts).
import type { Agent, AgentEntry, QueuedMessage, Usage } from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import { offeredOn } from '../../state/machine-agents.svelte';
import { tightest } from '../../usage';
import { WLIM } from '../../computer/words-r27-computer';

/** A thread's limit failure, where its last reply ended on one. */
export function limitOf(app: App, id: string | null | undefined): AgentEntry | undefined {
  const s = id ? app.shells.get(id) : undefined;
  const v = app.detail?.id === id ? app.detail : null;
  const e = v?.lastAgent;
  return s?.run === 'failed' && e?.state === 'failed' && e.failureKind === 'limit' ? e : undefined;
}

/** Whether the limit has reset by the app's clock: a known reset time that has passed. */
export const isBack = (e: AgentEntry, now: number) => e.resetsAt !== undefined && now >= e.resetsAt;

/** The "Go on" this line put in the queue to go at the reset (Send Later), if it is there. */
export function goOnQueued(queue: readonly QueuedMessage[], e: AgentEntry): QueuedMessage | undefined {
  return queue.find((q) => q.sendAt !== undefined && q.text === WLIM.goOnText && (e.resetsAt === undefined || Math.abs(q.sendAt - e.resetsAt) < 60_000));
}

/** The other agents that can run this thread on its computer, each with what it has left (the foot's figure: its
 *  tightest window), the one with the most left first; where nothing was read, last. Never a bot, never one with a
 *  problem (not installed, signed out). Usage is this computer's own, so another computer's agents show no figure. */
export function movesFor(app: App, id: string): { a: Agent; left: number | null }[] {
  const s = app.shells.get(id);
  if (!s) return [];
  const here = !s.machineId || !!app.machine(s.machineId)?.self;
  const usage: readonly Usage[] = here ? app.usage : [];
  return offeredOn(app, s.machineId, s.agentId)
    .filter((a) => a.id !== s.agentId && !a.bot && !a.problem)
    .map((a) => ({ a, left: tightest(usage.find((u) => u.agentId === a.id))?.left ?? null }))
    .sort((x, y) => (y.left ?? -1) - (x.left ?? -1));
}

/** Go on now, with the same agent: the short message. */
export const goOn = (app: App, id: string) => app.send(id, WLIM.goOnText);

/** R on a thread whose reply ended on a limit: Go on once the agent is back, and nothing before. False where the
 *  thread's failure is not a limit, so R retries as before. */
export function limitKey(app: App): boolean {
  const id = app.sel;
  const e = limitOf(app, id);
  if (!e || !id) return false;
  if (isBack(e, Date.now())) void goOn(app, id);
  return true;
}
