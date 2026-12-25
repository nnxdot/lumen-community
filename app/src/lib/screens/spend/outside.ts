// The engine already removes Lumen sessions from outside histories. Keep this a
// display projection so forecasts, project totals and budgets retain their scope.
import type * as P from '../../protocol/types';
import { foldSeries } from '../../agent-colour';
import type { PageRange } from './where';

export function rangeOfOutside(o: P.SpendOutside, range: PageRange): P.OutsideRange {
  return range === 'month' ? o.month : range === 1 ? o.day : range === 30 ? o.days30 : o.days90;
}

export function outsideOf(r: P.SpendReport, range: PageRange) {
  return r.outside?.on ? rangeOfOutside(r.outside, range) : undefined;
}

export const dollars = (a: number, b: number) => Math.round((a + b) * 1e6) / 1e6;

export function combinedSum(a: P.SpendSum, b: P.OutsideSum): P.SpendSum {
  return {
    usd: dollars(a.usd, b.usd),
    replies: a.replies + b.replies,
    priced: a.priced + b.priced,
    input: a.input + b.input,
    output: a.output + b.output,
    cacheRead: a.cacheRead + b.cacheRead,
    cacheWrite: a.cacheWrite + b.cacheWrite,
  };
}

export interface SpendChart extends P.SpendDaily {
  messages?: number[];
}

// Older engines mixed inferred money into the chart per agent. Keep each series with no inferred dollars. Align by calendar
// day (allowing for DST) or UTC hour before folding agent instances together.
export function chartOf(r: P.SpendReport, hourly = false): SpendChart | undefined {
  const outside = r.outside?.on ? r.outside : undefined;
  const a = hourly ? r.hourly : r.daily;
  const b = hourly ? outside?.hourly : outside?.daily;
  const base = a ?? b;
  if (!base) return;
  const days = 'hours' in base ? base.hours : base.days;
  if (days <= 0) return;
  if (!b) return { start: base.start, days, agents: foldSeries(base.agents), replies: base.replies };
  const offset = Math.round((base.start - b.start) / (hourly ? 3_600_000 : 86_400_000));
  const align = (v: number[]) => Array.from({ length: days }, (_, i) => v[i + offset] ?? 0);
  const messages = align(b.replies);
  const breakdown = hourly ? outside?.day : outside?.days90;
  const safeUsd = (key: string) => !breakdown?.sum.worked ||
    breakdown.agents.some(row => row.key === key && key !== '*' && !row.worked);
  return {
    start: base.start,
    days,
    agents: foldSeries([...(a?.agents ?? []), ...b.agents.map((s) => ({ key: s.key, usd: safeUsd(s.key) ? align(s.usd) : Array(days).fill(0), tokens: align(s.tokens) }))]),
    replies: messages.map((n, i) => n + (a?.replies[i] ?? 0)),
    messages,
  };
}
