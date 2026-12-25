import { foldSeries, kindKey } from '../agent-colour';
import type { SpendReport } from '../protocol/types';
import { chartOf } from './spend/outside';

// Spending reports tokens by agent kind, never a time series of subscription percentages.
// Keep that distinction when several subscriptions belong to the same agent.
export function tokenHistory(report: SpendReport | null, ids: string[]) {
  if (!report || !ids.length) return [];
  const chart = chartOf(report);
  const daily = chart ?? report.trend;
  if (!daily || daily.days < 1) return [];
  const visible = new Set(ids.map(kindKey));
  const count = Math.min(daily.days, 7);
  const series = chart ? chart.agents : foldSeries(daily.agents);
  return series.flatMap(({ key, tokens }) => {
    if (key === '*' || !visible.has(key) || tokens.length !== daily.days) return [];
    const values = tokens.slice(-count);
    if (values.some(n => !Number.isFinite(n) || n < 0)) return [];
    const total = values.reduce((sum, n) => sum + n, 0);
    if (!total) return [];
    const start = new Date(daily.start);
    const days = values.map((value, i) => {
      const date = new Date(start);
      date.setDate(start.getDate() + daily.days - count + i);
      return { value, date: date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) };
    });
    return [{ key, total, days, peak: Math.max(...values) }];
  });
}
