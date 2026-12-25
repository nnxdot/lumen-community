// Round 15 (lane keys): effort is a key of its own in the message box, between the agent's key and the access key
// (r15-swap/5-effort-menu-plain.png). What it offers is the chosen model's own levels (agents-a.ts effortsOf); a
// model that has none, or an agent with no effort setting, has no key at all. Changing the model keeps the effort
// where the new model has that level, else takes its nearest.
import type { Agent } from '../../protocol/types';
import { effortsOf } from '../../agents-a';

/** The levels the effort key offers for this agent and model, in the model's own order; [] for none (no key). */
export function effortLevels(agent: Agent | undefined, model?: string): string[] {
  if (!agent || (agent.can && !agent.can.includes('effort'))) return [];
  return effortsOf(agent, model ?? agent.defaultModel);
}

// The usual ladder, cheapest first, for telling which of another model's levels is nearest. Names it doesn't know
// are placed by where they stand in their own model's list.
const LADDER = ['none', 'off', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max'];

function rank(level: string, list: readonly string[]): number {
  const i = LADDER.indexOf(level.toLowerCase());
  if (i >= 0) return i / (LADDER.length - 1);
  const j = list.indexOf(level);
  return list.length > 1 ? Math.max(0, j) / (list.length - 1) : 0.5;
}

/** The effort to keep when the model changes from one with `from` levels to one with `to` levels: the same level
 *  where the new model has it, else its nearest (the cheaper of two as near); '' where the new model has none (the
 *  thread's effort is cleared); undefined when nothing needs changing (no effort chosen, or it is kept as it is). */
export function keptEffort(effort: string | undefined, from: readonly string[], to: readonly string[]): string | undefined {
  if (!effort) return undefined;
  if (to.includes(effort)) return undefined;
  if (!to.length) return '';
  const r = rank(effort, from);
  let best = to[0];
  let d = Infinity;
  for (const lv of to) {
    const x = Math.abs(rank(lv, to) - r);
    if (x < d - 1e-9) {
      d = x;
      best = lv;
    }
  }
  return best;
}

/** How many of the key's three bars are lit for a level: by where it stands among the model's levels; none lit when
 *  no level is chosen (the agent's own default). */
export function barsLit(effort: string | undefined, levels: readonly string[]): number {
  const i = effort ? levels.indexOf(effort) : -1;
  if (i < 0 || !levels.length) return 0;
  if (levels.length === 1) return 3;
  return Math.max(1, Math.round(1 + (i / (levels.length - 1)) * 2));
}
