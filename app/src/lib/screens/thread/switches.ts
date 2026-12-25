// Round 17 (lane compose, Sam's 14): one line per switch, saying only what changed. Choosing another agent sends the
// agent, then its model and its effort, each a change of its own, so the engine wrote two or three notices for one
// switch ("Claude Code API → OpenCode", then "Claude Haiku 5.5", then "Effort high"). Here notices of a switch that
// follow each other with nothing between, each within SAME of the one before, are one: from where the first began to
// where the last ended. Old threads read the same way, with nothing changed in what the engine keeps.
import type { Entry, NoticeEntry } from '../../protocol/types';

/** The most between two notices of one switch: the app sends a switch's parts at once. */
export const SAME = 5_000;

const KINDS = new Set(['agent-changed', 'model-changed', 'effort-changed']);
export const isSwitch = (e: Entry): e is NoticeEntry => e.type === 'notice' && KINDS.has(e.notice);

/** One switch's notices as one: an agent change where the agent changed (to its model and effort, from the agent
 *  only), else a model change (with the effort it ended on where that changed too), else an effort change; null where
 *  it ended where it began. One notice alone is itself. */
export function foldSwitch(run: readonly NoticeEntry[]): NoticeEntry | null {
  if (run.length === 1) return run[0];
  const first = run[0];
  const fromAgent = first.notice === 'agent-changed' ? first.fromAgentId : first.agentId;
  let agent = fromAgent;
  let agentMoved = false;
  let model: string | undefined;
  let fromModel: string | undefined;
  let modelMoved = false;
  let effort: string | undefined;
  let fromEffort: string | undefined;
  let effortMoved = false;
  for (const n of run) {
    if (n.notice === 'agent-changed') {
      agentMoved = true;
      agent = n.agentId;
      model = n.model;
      effort = undefined;
    } else if (n.notice === 'model-changed') {
      if (!modelMoved && !agentMoved) fromModel = n.fromModel;
      modelMoved = true;
      model = n.model;
    } else if (n.notice === 'effort-changed') {
      if (!effortMoved && !agentMoved) fromEffort = n.fromEffort;
      effortMoved = true;
      effort = n.effort;
    }
  }
  const base = { type: 'notice' as const, id: first.id, at: first.at };
  if (agentMoved && agent !== fromAgent) return { ...base, notice: 'agent-changed', agentId: agent, fromAgentId: fromAgent, model, effort };
  if (agentMoved) {
    // Away and back: what is left is the model and effort it ended on, where they differ from where it began.
    if (!model && !effort) return null;
    return model ? { ...base, notice: 'model-changed', agentId: agent, model, effort } : { ...base, notice: 'effort-changed', agentId: agent, effort };
  }
  if (modelMoved && model && model !== fromModel) return { ...base, notice: 'model-changed', agentId: agent, fromModel, model, ...(effortMoved && effort !== fromEffort ? { effort } : {}) };
  if (effortMoved && effort && effort !== fromEffort) return { ...base, notice: 'effort-changed', agentId: agent, fromEffort, effort };
  return null;
}

/** The entries with each switch's notices as one. */
export function foldSwitches(entries: readonly Entry[]): Entry[] {
  const out: Entry[] = [];
  let run: NoticeEntry[] = [];
  const end = () => {
    if (run.length) {
      const one = foldSwitch(run);
      if (one) out.push(one);
    }
    run = [];
  };
  for (const e of entries) {
    if (isSwitch(e) && (!run.length || e.at - run[run.length - 1].at <= SAME)) {
      run.push(e);
      continue;
    }
    end();
    if (isSwitch(e)) run.push(e);
    else out.push(e);
  }
  end();
  return out;
}
