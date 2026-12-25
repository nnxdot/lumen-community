// Round 22 (lane usage, drawing r22-usage U1): the Usage pop-up's blocks, worked out from what the engine sends and
// nothing more. One block per agent and account (each instance of an agent is its own account), tightest first:
// - `out`: signed out, first, as it needs her;
// - `limits`: its windows as small meters, each group of models (Antigravity's) a run of its own, and one line of
//   resets per run where equal times are said once ("week and Opus reset Mon 9:00");
// then every agent with nothing read yet folded into one row, "N not used yet".
// Round 23 (lane usage2): an agent or account with nothing to show at all has no row: one that reports no limit (an ACP
// agent, Pi), and an API-key account with no limit read (Claude Code on a key; its dollars are in Spending). `inUsage`.
// Usage carries no computer (protocol/types.ts `Usage`): this is the connected engine's own.
import type { Usage, UsageWindow } from './protocol/types';
import { leftOf, tightest, usageKind, windowsOf, byGroup, inUsage } from './usage';
import { meterLabel, resetsLine } from './words-usage-view';

export interface U1Agent {
  id: string;
  name: string;
  installed: boolean;
  plan?: string;
  signedOut?: boolean;
  apiKey?: boolean;
}
export interface U1Meter {
  w: UsageWindow;
  label: string;
  left: number;
}
export interface U1Run {
  group: string | null;
  models: string[];
  meters: U1Meter[];
  resets: string | null;
}
export type U1Block =
  | { kind: 'out'; id: string; name: string; acct?: string }
  | { kind: 'limits'; id: string; name: string; acct?: string; left: number; runs: U1Run[]; readAt?: number };
export interface U1 {
  blocks: U1Block[];
  unused: { id: string; name: string }[];
  readAt: number;
}

/** The blocks of the pop-up, tightest first. `agent` reads what the app knows of an agent. */
export function u1(usage: Usage[], agent: (id: string) => U1Agent | undefined, now: number): U1 {
  const blocks: U1Block[] = [];
  const unused: { id: string; name: string }[] = [];
  let readAt = 0;
  for (const u of usage) {
    const a = agent(u.agentId);
    // The agents that are here and have something to show (`inUsage`).
    if (!inUsage(u, a)) continue;
    readAt = Math.max(readAt, u.readAt ?? 0);
    const name = a?.name ?? u.agentId;
    const acct = a?.plan;
    const kind = usageKind(u);
    if (a?.signedOut) blocks.push({ kind: 'out', id: u.agentId, name, ...(acct ? { acct } : {}) });
    else if (kind === 'limits' || u.resetTickets?.count) {
      const t = tightest(u);
      const ws = windowsOf(u).map((w) => ({ w, label: meterLabel(w), left: leftOf(w) }));
      const runs = byGroup(ws, (m) => m.w).map((g) => ({ group: g.group, models: g.models, meters: g.items, resets: resetsLine(g.items, now) }));
      // Runs of a group whose resets read the same say them once, under the last.
      for (let i = 0; i < runs.length - 1; i++) if (runs[i].resets && runs.slice(i + 1).every((r) => r.resets === runs[i].resets)) runs[i].resets = null;
      blocks.push({ kind: 'limits', id: u.agentId, name, ...(acct ? { acct } : {}), left: t?.left ?? 100, runs, ...(u.readAt ? { readAt: u.readAt } : {}) });
    } else unused.push({ id: u.agentId, name });
  }
  const rank = (b: U1Block) => (b.kind === 'out' ? -1 : b.left);
  // A stable sort: equal figures keep the engine's order.
  const order = blocks.map((b, i) => [b, i] as const).sort((x, y) => rank(x[0]) - rank(y[0]) || x[1] - y[1]);
  return { blocks: order.map((x) => x[0]), unused, readAt };
}
