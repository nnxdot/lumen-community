// Plan limit alerts (SHELL-18; Lumen's LimitAlerts, system/LimitAlerts.kt): a notice when an agent's plan limit
// passes 80%, and again at 95%, once each per limit window, and ready again once that window resets. Worked out on
// this device from the usage the engine already sends (`usage`), as Lumen did: no engine change. What has been said is
// kept on this device by computer, agent, window and model, with the reset it was said for; a new reset time is a new
// window. With the setting off nothing is said, but what is passed is still noted, so turning it on again does not
// bring up crossings already gone by. The demo says nothing.
import type { Usage } from '../../protocol/types';

export const STEPS = [80, 95];
/** Reset times closer than this are one window's: the shortest window is five hours. */
const SAME = 30 * 60_000;
export interface Told {
  resets: number | null;
  step: number;
}
export interface Crossing {
  agentId: string;
  name: Usage['windows'][number]['name'];
  model?: string;
  usedPct: number;
  resetsAt?: number;
}

/** What to say now, and what to keep: pure, so the rules are tested apart from any page. */
export function check(told: Record<string, Told>, usage: readonly Usage[], now: number, on: boolean): { say: Crossing[]; keep: Record<string, Told> } {
  const keep: Record<string, Told> = { ...told };
  const say: Crossing[] = [];
  for (const u of usage) {
    if (!u.readable) continue;
    for (const w of u.windows) {
      const key = [u.agentId, w.name, w.model ?? ''].join('|');
      const resets = w.resetsAt ?? null;
      // Past its reset: the figure is the old window's. Nothing to say, and the next window starts fresh.
      if (resets !== null && resets <= now) {
        delete keep[key];
        continue;
      }
      const was = told[key];
      const before = was && (was.resets === null || resets === null ? was.resets === resets : Math.abs(was.resets - resets) < SAME) ? was : undefined;
      let passed = -1;
      STEPS.forEach((s, i) => w.usedPct >= s && (passed = i));
      const said = before?.step ?? -1;
      if (passed > said) {
        if (on) say.push({ agentId: u.agentId, name: w.name, ...(w.model ? { model: w.model } : {}), usedPct: w.usedPct, ...(w.resetsAt ? { resetsAt: w.resetsAt } : {}) });
        keep[key] = { resets, step: passed };
      } else if (!before) delete keep[key];
    }
  }
  return { say, keep };
}
