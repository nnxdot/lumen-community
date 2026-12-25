// What is left of an agent's limit (POLISH.md 22 and 33), from the usage the engine already sends (`usage`): the
// first window's share left, 0 to 100, or null where the engine could not read the agent's limits.
import type { Usage } from '../../protocol/types';
import { meterTone } from '../../words';

export function leftOf(usage: readonly Usage[], agentId: string): number | null {
  const u = usage.find((x) => x.agentId === agentId);
  const w = u?.readable ? u.windows[0] : undefined;
  return w ? Math.max(0, Math.min(100, Math.round(100 - w.usedPct))) : null;
}
export { meterTone };
