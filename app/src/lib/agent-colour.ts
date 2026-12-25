// r24-usage, item 13 (Sam: "agent colors are still not matching their logos. Claude Code should be orange and Codex
// blue, do this for all agents" and "it should only show 1 of each and they all collapse into their own"): one colour
// per agent kind, the same in Spending's chart, legend and By agent list and in the usage bars, through the theme's
// tokens (`--color-sp-<kind>`, styles/dark.css: a coloured logo follows its comet's ag-* token, a black or white logo
// has a colour of its own no other agent uses), and every instance of an agent folded into one entry
// (`claude`, `claude~2` and `claude~api` are one Claude Code).
import type * as P from './protocol/types';

/** The kinds with a colour token of their own; any other agent is `other`. */
export const AGENT_KINDS = ['claude', 'codex', 'antigravity', 'muse', 'opencode', 'cursor', 'devin', 'pi', 'demo', 'other'] as const;
export type AgentKind = (typeof AGENT_KINDS)[number];

/** The agent an id belongs to, every instance together (the engine's `base_of`): `claude~work` is `claude`. */
export const kindKey = (agentId: string): string => (agentId === '*' ? '*' : agentId.split('~')[0]);

/** The colour kind of an agent id: its own for the known agents, `demo` for the Demo agent, `other` for the rest. */
export function agentKind(agentId: string | undefined): AgentKind {
  const k = kindKey(agentId ?? '').toLowerCase();
  if (k === 'fake' || k === 'demo') return 'demo';
  return (AGENT_KINDS as readonly string[]).includes(k) ? (k as AgentKind) : 'other';
}

/** An agent's colour as a CSS value from the theme (`*`, the rest together, is the quiet grey). */
export function agentColour(agentId: string | undefined): string {
  if (agentId === '*') return 'var(--color-spr)';
  return `var(--color-sp-${agentKind(agentId)})`;
}

const SUM_KEYS = ['usd', 'replies', 'priced', 'input', 'output', 'cacheRead', 'cacheWrite'] as const;

/** A breakdown's rows with every instance of an agent summed into one row under the agent's own id, in the order of
 *  each agent's first row. */
export function foldRows<R extends P.SpendRow>(rows: R[]): R[] {
  const out = new Map<string, R>();
  for (const r of rows) {
    const key = kindKey(r.key);
    const had = out.get(key);
    if (!had) {
      out.set(key, { ...r, key });
      continue;
    }
    for (const k of SUM_KEYS) (had as P.SpendSum)[k] = Math.round(((had as P.SpendSum)[k] + r[k]) * 1e6) / 1e6;
  }
  return [...out.values()];
}

/** Series by day (or hour) with every instance of an agent summed into one, in the order of each agent's first; the
 *  rest (`*`) stays last. */
export function foldSeries(series: P.SpendSeries[]): P.SpendSeries[] {
  const out = new Map<string, P.SpendSeries>();
  for (const s of series) {
    const key = kindKey(s.key);
    const had = out.get(key);
    if (!had) {
      out.set(key, { key, usd: [...s.usd], tokens: [...s.tokens] });
      continue;
    }
    const n = Math.max(had.usd.length, s.usd.length);
    for (let i = 0; i < n; i++) {
      had.usd[i] = Math.round(((had.usd[i] ?? 0) + (s.usd[i] ?? 0)) * 1e6) / 1e6;
      had.tokens[i] = (had.tokens[i] ?? 0) + (s.tokens[i] ?? 0);
    }
  }
  const v = [...out.values()];
  return [...v.filter((s) => s.key !== '*'), ...v.filter((s) => s.key === '*')];
}
