// Round 23 settings, lane alerts (docs/reports/R23S-ALERTS.md): Notifications and Spending as redrawn. The quiet
// hours' day clock (polish 12), the alert marks against the Inbox's own (polish 11), and what the Spending pane draws
// from the engine's report (polish 13 and the pane), all pure; the panes' words come from the lane's own words file.
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { atFraction, clockWord, inside, keyed, shaded, snap, tickWord, DAY } from '../src/lib/notify/quiet-clock';
import { ALERT_MARKS } from '../src/lib/screens/settings/alert-marks';
import { budgetBar, paneDays, sparkline, spanOf } from '../src/lib/screens/spend/spend-pane';
import type * as P from '../src/lib/protocol/types';

const src = (f: string) => readFileSync(new URL(`../src/lib/${f}`, import.meta.url), 'utf8');

describe('quiet hours on a day clock (12)', () => {
  it('shades one part, or two across midnight, and none for equal times', () => {
    expect(shaded(9 * 60, 17 * 60)).toEqual([{ left: 37.5, width: (8 / 24) * 100 }]);
    const two = shaded(22 * 60, 7 * 60);
    expect(two).toHaveLength(2);
    expect(two[0]).toEqual({ left: 0, width: (7 / 24) * 100 });
    expect(two[1].left).toBeCloseTo((22 / 24) * 100);
    expect(two[0].width + two[1].width).toBeCloseTo((9 / 24) * 100);
    expect(shaded(0, 7 * 60)).toEqual([{ left: 0, width: (7 / 24) * 100 }]);
    expect(shaded(22 * 60, 0)).toEqual([{ left: (22 / 24) * 100, width: 100 - (22 / 24) * 100 }]);
    expect(shaded(600, 600)).toEqual([]);
  });
  it('knows when now is inside, from inclusive to exclusive, across midnight too', () => {
    expect(inside(22 * 60, 7 * 60, 23 * 60)).toBe(true);
    expect(inside(22 * 60, 7 * 60, 3 * 60)).toBe(true);
    expect(inside(22 * 60, 7 * 60, 7 * 60)).toBe(false);
    expect(inside(22 * 60, 7 * 60, 22 * 60)).toBe(true);
    expect(inside(22 * 60, 7 * 60, 12 * 60)).toBe(false);
    expect(inside(9 * 60, 17 * 60, 12 * 60)).toBe(true);
    expect(inside(9 * 60, 17 * 60, 18 * 60)).toBe(false);
    expect(inside(600, 600, 600)).toBe(false);
  });
  it('snaps a drag to 15 minutes and keeps it inside the day', () => {
    expect(snap(22 * 60 + 7)).toBe(22 * 60);
    expect(snap(22 * 60 + 8)).toBe(22 * 60 + 15);
    expect(snap(DAY)).toBe(0);
    expect(snap(-15)).toBe(DAY - 15);
    expect(atFraction(0.5)).toBe(12 * 60);
    expect(atFraction(-1)).toBe(0);
    expect(atFraction(2)).toBe(0);
    expect(atFraction(0.999)).toBe(0);
  });
  it('moves with the keys as a slider does, round midnight', () => {
    expect(keyed(600, 'ArrowRight')).toBe(615);
    expect(keyed(600, 'ArrowUp')).toBe(615);
    expect(keyed(600, 'ArrowLeft')).toBe(585);
    expect(keyed(0, 'ArrowLeft')).toBe(DAY - 15);
    expect(keyed(DAY - 15, 'ArrowRight')).toBe(0);
    expect(keyed(600, 'PageUp')).toBe(660);
    expect(keyed(30, 'PageDown')).toBe(DAY - 30);
    expect(keyed(600, 'Home')).toBe(0);
    expect(keyed(600, 'End')).toBe(DAY - 15);
    expect(keyed(600, 'a')).toBeNull();
    expect(keyed(600, 'Tab')).toBeNull();
  });
  it('says a time as the device does: "10 PM" on a 12-hour clock, "22:00" on a 24-hour one', () => {
    expect(clockWord(22 * 60, 'en-US')).toBe('10 PM');
    expect(clockWord(22 * 60 + 30, 'en-US')).toBe('10:30 PM');
    expect(clockWord(7 * 60, 'en-US')).toBe('7 AM');
    expect(clockWord(22 * 60, 'en-GB')).toBe('22:00');
    expect(tickWord(0, 'en-US')).toBe('12 AM');
    expect(tickWord(DAY, 'en-US')).toBe('12 AM');
    expect(tickWord(18 * 60, 'en-US')).toBe('6 PM');
  });
});

describe('each alert with the mark the Inbox gives it (11)', () => {
  it("matches the Inbox's own table, icon and colour, for every kind the Inbox has", () => {
    const row = src('screens/InboxRow.svelte');
    for (const k of ['request', 'question', 'failure', 'review'] as const) {
      const m = new RegExp(`\\b${k}: \\['([a-z-]+)', '([a-z]+)'\\]`).exec(row);
      expect(m, k).not.toBeNull();
      expect(ALERT_MARKS[k], k).toEqual({ icon: m![1], tone: m![2] });
    }
  });
  it('draws each mark in the tone class the Inbox uses, with a rule for each colour', () => {
    const css = src('screens/settings/notify.css');
    for (const t of ['amber', 'ask', 'red', 'green']) expect(css).toContain(`.ntm.rt-${t} {\n  color: var(--color-${t});`);
    const pane = src('screens/settings/Notifications.svelte');
    expect(pane).toContain('rt-{ALERT_MARKS[k].tone}');
    // Plan limits are in the same card as the rest.
    expect(pane).toContain("data-alert=\"plan\"");
    // Money left for Spending.
    expect(pane).not.toContain('SpendSettings');
  });
});

const sum = (usd: number, tokens = 0, replies = 1): P.SpendSum => ({ usd, replies, priced: usd > 0 ? replies : 0, input: tokens, output: 0, cacheRead: 0, cacheWrite: 0 });
const day0 = new Date(2026, 11, 1).getTime();
const dayN = (i: number) => new Date(2026, 11, 1 + i).getTime();
function report(over: Partial<P.SpendReport> = {}): P.SpendReport {
  const days = [1, 2, 0, 4, 3].map((u, i) => ({ day: dayN(i), ...sum(u, u * 1000) }));
  return {
    start: day0,
    end: new Date(2027, 0, 1).getTime(),
    now: dayN(4) + 3_600_000,
    month: sum(10, 10_000, 5),
    today: sum(3, 3000),
    days,
    projects: [],
    agents: [],
    models: [],
    threads: [],
    budgets: [],
    ...over,
  };
}
function daily(n: number): P.SpendDaily {
  // The last n days end today (dayN(4)); Claude spends 1 a day, Codex 0.5 on even days, the rest 0.1 on the last day.
  const start = new Date(2026, 11, 6 - n).getTime();
  const claude = Array.from({ length: n }, () => 1);
  const codex = Array.from({ length: n }, (_, i) => (i % 2 ? 0 : 0.5));
  const rest = Array.from({ length: n }, (_, i) => (i === n - 1 ? 0.1 : 0));
  return {
    start,
    days: n,
    agents: [
      { key: 'claude', usd: claude, tokens: claude.map((x) => x * 1000) },
      { key: 'codex', usd: codex, tokens: codex.map((x) => x * 1000) },
      { key: '*', usd: rest, tokens: rest.map((x) => x * 1000) },
    ],
    replies: Array.from({ length: n }, () => 1),
  };
}

describe('the Spending pane (13)', () => {
  it('spans the month so far, the last 7 days, or today', () => {
    const r = report();
    expect(spanOf(r, 'month')).toBe(5);
    expect(spanOf(r, 'week')).toBe(7);
    expect(spanOf(r, 'day')).toBe(1);
  });
  it("draws the range's days by agent from the engine's daily figures, each agent's total biggest first", () => {
    const r = report({ daily: daily(90) });
    const m = paneDays(r, 'month', false);
    expect(m.split).toBe(true);
    expect(m.days).toHaveLength(5);
    expect(m.days.at(-1)!.t).toBe(dayN(4));
    expect(m.totals.map((x) => x.key)).toEqual(['claude', 'codex', '*']);
    expect(m.totals[0].v).toBe(5);
    expect(m.days.at(-1)!.parts.map((x) => x.key)).toContain('*');
    const w = paneDays(r, 'week', false);
    expect(w.days).toHaveLength(7);
    const d = paneDays(r, 'day', true);
    expect(d.days).toHaveLength(1);
    expect(d.days[0].total).toBe(1000 + 500 * Number((89 % 2) === 0) + 100);
    expect(d.top).toBe(d.days[0].total);
  });
  it('leaves out an agent with nothing in the range', () => {
    const dl = daily(90);
    dl.agents[1].usd = dl.agents[1].usd.map((x, i) => (i < 85 ? x : 0));
    const w = paneDays(report({ daily: dl }), 'day', false);
    expect(w.totals.map((x) => x.key)).toEqual(['claude', '*']);
  });
  it("draws the month's days as one series where the engine keeps none by agent", () => {
    const m = paneDays(report(), 'month', false);
    expect(m.split).toBe(false);
    expect(m.totals).toEqual([]);
    expect(m.days.map((x) => x.total)).toEqual([1, 2, 0, 4, 3]);
    expect(m.days[2].parts).toEqual([]);
    expect(m.top).toBe(4);
    expect(paneDays(report(), 'week', true).days).toHaveLength(5);
  });
  it('draws the month so far as a rising line', () => {
    const pts = sparkline(report(), false)
      .split(' ')
      .map((p) => p.split(',').map(Number));
    expect(pts).toHaveLength(5);
    expect(pts[0][0]).toBe(0);
    expect(pts.at(-1)![0]).toBe(120);
    for (let i = 1; i < pts.length; i++) expect(pts[i][1]).toBeLessThanOrEqual(pts[i - 1][1]);
    expect(pts.at(-1)![1]).toBe(2);
    expect(sparkline(report({ days: [{ day: day0, ...sum(1) }] }), false)).toBe('');
    // Nothing spent yet: no flat line.
    expect(sparkline(report({ days: [0, 0, 0].map((_, i) => ({ day: dayN(i), ...sum(0) })) }), false)).toBe('');
  });
  it('fills each budget, accent below 80%, amber past it, red at the limit, in dollars or tokens', () => {
    expect(budgetBar({ usd: 40, spent: 18, level: 'ok' })).toMatchObject({ pct: 45, tone: 'ok', tokens: false });
    expect(budgetBar({ projectId: 'p', usd: 15, spent: 12.82, level: 'warn' })).toMatchObject({ pct: 85, tone: 'warn' });
    expect(budgetBar({ usd: 10, spent: 14, level: 'over' })).toMatchObject({ share: 1, pct: 100, tone: 'over' });
    expect(budgetBar({ usd: 0, spent: 0, level: 'ok', unit: 'tokens', tokens: 1000, spentTokens: 250 })).toMatchObject({ pct: 25, tokens: true, used: 250, of: 1000 });
  });
  it("colours each agent by its own token and the rest in grey, with no colour of its own", () => {
    const pane = src('screens/settings/Spending.svelte');
    // r24-usage: by its logo's colour (lib/agent-colour.ts), the one every Spending chart uses.
    expect(pane).toContain('agentColour(key)');
    expect(pane).not.toMatch(/#[0-9a-f]{3,8}\b/i);
    const css = src('screens/spend/spend-pane.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
  });
});
