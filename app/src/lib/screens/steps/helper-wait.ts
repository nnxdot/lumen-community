import type { Entry, Step, ThreadShell, WaitingOn } from '../../protocol/types';

// Side state is independent of the parent reply. A steer can move a running
// card to another entry before the completion for its old entry arrives.
export function finishedSide(step: Step, sides: readonly ThreadShell[]): boolean {
  if (!step.thread || step.kind !== 'agent' || step.remote) return false;
  const side = sides.find(s => s.id === step.thread && s.sideOf?.kind === 'helper');
  return !!side && side.run !== 'working' && side.run !== 'waiting';
}

export function visibleWait(wait: WaitingOn | undefined, steps: readonly Step[], sides: readonly ThreadShell[]): WaitingOn | undefined {
  if (!wait?.agents || !steps.some(step => finishedSide(step, sides))) return wait;
  const agents = activeHelpers(steps, [], sides).length;
  if (!agents && !wait.commands && !wait.watches) return;
  return { ...wait, agents };
}

/** The same helpers for the header and the live reply, including helpers of an older reply. */
export function activeHelpers(reply: readonly Step[], entries: readonly Entry[], sides: readonly ThreadShell[]): Step[] {
  const steps: Step[] = [];
  for (const s of reply) {
    if (s.kind === 'agent' && !s.parent && !s.remote && s.state === 'running' && !finishedSide(s, sides)) steps.push(s);
  }
  // A Lumen helper can outlive the reply that started it, even past the loaded page.
  for (const side of sides) {
    if (side.sideOf?.kind !== 'helper' || (side.run !== 'working' && side.run !== 'waiting')) continue;
    if (steps.some((s) => s.thread === side.id)) continue;
    const entry = entries.findLast((e) => e.id === side.sideOf?.entryId);
    const card = entry?.type === 'agent' && entry.steps.find((s) => s.thread === side.id);
    if (card && card.state !== 'running') continue;
    steps.push(card || { id: side.id, kind: 'agent', state: 'running', startedAt: side.createdAt, title: side.title, thread: side.id });
  }
  return steps;
}

// Remote agent cards report their own lifecycle. Include them in the activity
// panel without changing the engine's wait or steering semantics.
export function panelHelpers(reply: readonly Step[], entries: readonly Entry[], sides: readonly ThreadShell[]): Step[] {
  const active = activeHelpers(reply, entries, sides);
  // Unlike side threads, a remote card stays on the entry that started it.
  // After a follow-up, a newer snapshot of that card takes precedence.
  const seen = new Set<string>();
  function collect(steps: readonly Step[]) {
    for (const step of steps) {
      const r = step.remote;
      if (!r || step.kind !== 'agent' || step.parent || seen.has(r.threadId)) continue;
      seen.add(r.threadId);
      if (step.state === 'running' && !['finished', 'failed', 'stopped'].includes(r.state)) active.push(step);
    }
  }
  collect(reply);
  for (let i = entries.length - 1; i >= 0; i--) {
    const entry = entries[i];
    if (entry.type === 'agent' && entry.steps !== reply) collect(entry.steps);
  }
  return active;
}

// The engine clears waitingOn during the main agent's own steps and text.
// Keep the displayed helper interval continuous without changing engine or queue state.
export function replyWait(shell: ThreadShell | undefined, active: readonly Step[], previous?: WaitingOn, known?: { steps: readonly Step[]; sides: readonly ThreadShell[] }): WaitingOn | undefined {
  if (shell?.run !== 'working') return;

  const wait = known ? visibleWait(shell.waitingOn, known.steps, known.sides) : shell.waitingOn;
  if (!active.length || (wait && !wait.agents)) return wait;
  const since = previous?.agents ? previous.since : wait?.since ?? Math.min(...active.map((s) => s.startedAt));
  return { ...wait, agents: Math.max(active.length, wait?.agents ?? 0), since };
}
