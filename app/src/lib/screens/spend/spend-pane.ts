// Round 23 settings, lane alerts: what Settings' Spending pane draws (lumen-next-drawings/r23-settings/index.html
// "spending", polish.html 13), worked out from the report the engine already sends (`spend.get`). Pure, so it is
// tested apart from the page. The days by agent come from `daily` (the last 90 calendar days by agent, the biggest six
// and the rest as `*`, round 13); an engine older than that sends none, and the chart then draws the month's days
// from `days` as one series with no agent split (`split: false`). No engine change.
import type * as P from '../../protocol/types';
import { allTokens } from './unit.svelte';
// r24-usage: one entry per agent, every instance folded in (`claude~2` is Claude Code).
import { chartOf } from './outside';

export type SpendRange = 'month' | 'week' | 'day';
export interface AgentPart {
  key: string;
  v: number;
}
export interface PaneDay {
  t: number;
  total: number;
  parts: AgentPart[];
}
export interface PaneDays {
  days: PaneDay[];
  /** Each series' total over the range, biggest first; zeros left out. */
  totals: AgentPart[];
  /** False when the engine keeps no figures by agent and day: the days are the month's, as one series. */
  split: boolean;
  top: number;
}

const DAY = 86_400_000;

/** How many days a range covers: the month so far, the last 7, or today. */
export function spanOf(r: P.SpendReport, range: SpendRange): number {
  if (range === 'day') return 1;
  if (range === 'week') return 7;
  return Math.max(1, r.days.length);
}

/** The range's days, oldest first, each by agent, in dollars or tokens. */
export function paneDays(r: P.SpendReport, range: SpendRange, tokens: boolean): PaneDays {
  const n = spanOf(r, range);
  const d = chartOf(r);
  if (d && d.days > 0) {
    const from = Math.max(0, d.days - n);
    const d0 = new Date(d.start);
    const days: PaneDay[] = [];
    for (let i = from; i < d.days; i++) {
      const parts = d.agents.map((s) => ({ key: s.key, v: (tokens ? s.tokens[i] : s.usd[i]) ?? 0 })).filter((x) => x.v > 0);
      days.push({ t: new Date(d0.getFullYear(), d0.getMonth(), d0.getDate() + i).getTime(), total: parts.reduce((a, x) => a + x.v, 0), parts });
    }
    const totals = d.agents
      .map((s) => ({ key: s.key, v: (tokens ? s.tokens : s.usd).slice(from).reduce((a, x) => a + (x ?? 0), 0) }))
      .filter((x) => x.v > 0)
      .sort((a, b) => b.v - a.v || Number(a.key === '*') - Number(b.key === '*'));
    return { days, totals, split: true, top: Math.max(0, ...days.map((x) => x.total)) };
  }
  // An older engine: the month's days only, all agents together; a week or a day is the month's last ones.
  const month = r.days.slice(-n);
  const days = month.map((x) => {
    const v = tokens ? allTokens(x) : x.usd;
    return { t: x.day, total: v, parts: v > 0 ? [{ key: '', v }] : [] };
  });
  return { days, totals: [], split: false, top: Math.max(0, ...days.map((x) => x.total)) };
}

/** The month so far as a running total, one point a day, 0 to 1 high, for the sparkline beside the figure. */
export function sparkline(r: P.SpendReport, tokens: boolean, w = 120, h = 32): string {
  const vals = r.outside?.on && r.outside.daily.days
    ? paneDays(r, 'month', tokens).days.map(d => d.total)
    : r.days.map((x) => (tokens ? allTokens(x) : x.usd));
  if (vals.length < 2) return '';
  let run = 0;
  const cum = vals.map((v) => (run += v));
  const top = cum.at(-1) ?? 0;
  if (top <= 0) return '';
  const pad = 2;
  return cum.map((v, i) => `${((i / (cum.length - 1)) * w).toFixed(1)},${(h - pad - (v / top) * (h - pad * 2)).toFixed(1)}`).join(' ');
}

export type BudgetTone = 'ok' | 'warn' | 'over';
export interface BudgetBar {
  b: P.Budget;
  share: number;
  pct: number;
  tone: BudgetTone;
  tokens: boolean;
  used: number;
  of: number;
}
/** A budget as a bar: how full, in the accent below 80%, amber past it, red at the limit (the engine's level). */
export function budgetBar(b: P.Budget): BudgetBar {
  const tokens = b.unit === 'tokens';
  const of = tokens ? (b.tokens ?? 0) : b.usd;
  const used = tokens ? (b.spentTokens ?? 0) : b.spent;
  const share = Math.min(1, used / Math.max(1e-9, of));
  return { b, share, pct: Math.round(share * 100), tone: b.level, tokens, used, of };
}

/** Today at local midnight, for telling which bar is today's. */
export const dayStart = (t: number) => {
  const d = new Date(t);
  return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
};
export const sameDay = (a: number, b: number) => Math.abs(dayStart(a) - dayStart(b)) < DAY / 2;
