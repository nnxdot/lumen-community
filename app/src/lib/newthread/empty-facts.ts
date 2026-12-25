// Round 26 (lane newthread, Sam's 24): what the agent's tile on the empty New thread says, from the usage the engine
// already sends: what is left of its first limit and when that resets ("2% left this week · resets in 7h 56m", red
// when it is low), else what can be said (no limits at all, paid by use with a key, or not read from here).
import type { Agent, Usage } from '../protocol/types';
import { meterTone, resetsIn, dot } from '../words';
import { WNT } from '../words-r26-newthread';

export interface TileFacts {
  line: string;
  /** What is left, 0 to 100, where the engine read it. */
  left: number | null;
  low: boolean;
}

export function tileFacts(usage: readonly Usage[], agent: Agent | undefined, far: boolean, now: number): TileFacts {
  const none = (line: string): TileFacts => ({ line, left: null, low: false });
  if (!agent) return none('');
  // Round 22: usage is this computer's own, so nothing is said of an agent on another one.
  if (far) return none(WNT.unreadLine(agent.name));
  const u = usage.find((x) => x.agentId === agent.id);
  if (u?.noLimits) return none(WNT.noLimitsLine);
  const w = u?.readable ? u.windows[0] : undefined;
  if (!w) return none(agent.apiKey ? WNT.apiKey : WNT.unreadLine(agent.name));
  const left = Math.max(0, Math.min(100, Math.round(100 - w.usedPct)));
  return { line: dot(WNT.left(left, WNT.window(w.name)), resetsIn(w.resetsAt, now)), left, low: meterTone(left) === 'low' };
}
