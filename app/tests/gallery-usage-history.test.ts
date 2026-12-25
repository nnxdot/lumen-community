import { describe, expect, it } from 'vitest';
import type { SpendReport, SpendSeries } from '../src/lib/protocol/types';
import { tokenHistory } from '../src/lib/screens/usage-history';

const series = (key: string, tokens: number[]): SpendSeries => ({ key, tokens, usd: tokens.map(() => 3) });
const report = (...agents: SpendSeries[]) => ({
  daily: { start: new Date(2026, 11, 1).getTime(), days: 8, agents, replies: Array(8).fill(1) },
} as SpendReport);

describe('Usage history', () => {
  it('shows one week per visible agent kind, with no duplicate accounts or catch-all row', () => {
    const days = [100, 1, 2, 3, 4, 5, 6, 7];
    const data = report(series('codex', days), series('codex~work', days), series('claude', days), series('*', days));
    const rows = tokenHistory(data, ['codex~work', 'codex']);
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ key: 'codex', total: 56, peak: 14 });
    expect(rows[0].days.map(d => d.value)).toEqual([2, 4, 6, 8, 10, 12, 14]);
    expect(days[1]).toBe(1);
    expect(tokenHistory(data, [])).toEqual([]);
  });

  it('omits absent, incomplete or invalid token histories, including cost-only data', () => {
    expect(tokenHistory(null, ['codex'])).toEqual([]);
    for (const values of [[], [1], Array(8).fill(0), Array(8).fill(-1), Array(8).fill(NaN)]) {
      expect(tokenHistory(report(series('codex', values)), ['codex'])).toEqual([]);
    }
  });

  it('supports an older report with only a trend', () => {
    const data = report(series('claude~other', Array(8).fill(2)));
    data.trend = { ...data.daily!, projects: [] };
    delete data.daily;
    expect(tokenHistory(data, ['claude'])[0].total).toBe(14);
  });
});
