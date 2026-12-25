// Round 28, lane spending: the calmer Spending page (Sam's 110, way A of r28-notes/25-spending.html) and the budgets
// set in place in Settings → Spending (Sam's 115). What the page draws from the report (where.ts), the budget field's
// token text, where each piece went, and that the files this lane wrote carry no colour of their own (THEMES.md).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import type { SpendReport, SpendRow, SpendSum } from '../src/lib/protocol/types';
import { monthFrom, monthLength, sourceOf, sumOf, whereList } from '../src/lib/screens/spend/where';
import { tokenText } from '../src/lib/screens/spend/budget-text';
import { parseTokens } from '../src/lib/screens/spend/amount';
import { rangeOf, spendView } from '../src/lib/screens/spend/unit.svelte';
import { WR28 } from '../src/lib/screens/spend/words-r28-spending';

const zero: SpendSum = { usd: 0, replies: 0, priced: 0, input: 0, output: 0, cacheRead: 0, cacheWrite: 0 };
const sum = (o: Partial<SpendSum>): SpendSum => ({ ...zero, ...o });
const row = (key: string, usd: number, tokens: number, replies = 1): SpendRow => ({ ...sum({ usd, input: tokens, replies, priced: usd > 0 ? replies : 0 }), key });
const now = new Date(2026, 11, 8, 10).getTime();

function report(over: Partial<SpendReport> = {}): SpendReport {
  return {
    start: new Date(2026, 11, 1).getTime(),
    end: new Date(2027, 0, 1).getTime(),
    now,
    month: sum({ usd: 40, replies: 271, input: 12e6, output: 1.5e6, cacheRead: 301e6 }),
    today: zero,
    days: Array.from({ length: 8 }, (_, i) => ({ ...zero, day: new Date(2026, 11, 1 + i).getTime() })),
    projects: [row('p1', 10, 100), row('p2', 20, 200), row('', 1, 10)],
    agents: [row('claude', 30, 300), row('claude~2', 5, 50), row('codex', 4, 40), row('opencode', 0, 999)],
    models: Array.from({ length: 14 }, (_, i) => row(`m${i}`, 14 - i, 1000 - i)),
    threads: [],
    budgets: [],
    recent: { day: sum({ usd: 2, replies: 23 }), days30: sum({ usd: 41, replies: 295 }), days90: sum({ usd: 42, replies: 296 }) },
    ...over,
  };
}

describe("Spending, one range for the headline and chart (Sam's 110)", () => {
  it('starts on the month so far, and 24 hours only where the engine sends the hours', () => {
    spendView.range = 'month';
    expect(rangeOf(report())).toBe('month');
    spendView.range = 1;
    expect(rangeOf(report())).toBe(30);
    spendView.range = 'month';
  });
  it("the headline is the range's own sum", () => {
    const r = report();
    expect(sumOf(r, 'month').replies).toBe(271);
    expect(sumOf(r, 1).replies).toBe(23);
    expect(sumOf(r, 30).replies).toBe(295);
    expect(sumOf(r, 90).replies).toBe(296);
    // An engine without the last days: the month.
    expect(sumOf(report({ recent: undefined }), 30).replies).toBe(271);
  });
  it("finds the month's first day in the 90 days, and the month's length for its empty slots", () => {
    const daily = { start: 0, days: 90, agents: [], replies: [] };
    expect(monthFrom(report({ daily }))).toBe(82);
    expect(monthFrom(report())).toBe(-1);
    expect(monthLength(now)).toBe(31);
    expect(monthLength(new Date(2027, 1, 3).getTime())).toBe(28);
  });
  it('says the period in words', () => {
    expect(WR28.period('month', now)).toBe('December so far');
    expect(WR28.period(1, now)).toBe('the last 24 hours');
    expect(WR28.periodShort(30, now)).toBe('Last 30 days');
    expect(WR28.repliesIn(271, 'December so far')).toBe('271 replies in December so far');
  });
});

describe("Where it went: one list, top five and the rest folded (Sam's 110)", () => {
  it('shows the top five and folds the rest, with what they come to', () => {
    const l = whereList(report(), 'model', 'month', false);
    expect(l.top.map((x) => x.key)).toEqual(['m0', 'm1', 'm2', 'm3', 'm4']);
    expect(l.more).toHaveLength(9);
    expect(l.moreUsd).toBe(9 + 8 + 7 + 6 + 5 + 4 + 3 + 2 + 1);
    expect(l.top[0].share).toBe(1);
    expect(l.period).toBe('month');
  });
  it('never folds one row alone', () => {
    const models = Array.from({ length: 6 }, (_, i) => row(`m${i}`, 6 - i, 10));
    const l = whereList(report({ models }), 'model', 'month', false);
    expect(l.top).toHaveLength(6);
    expect(l.more).toHaveLength(0);
  });
  it('folds every instance of an agent into one, and in dollars puts the tokens-only ones last, with no bar', () => {
    const l = whereList(report(), 'agent', 'month', false);
    expect(l.top.map((x) => x.key)).toEqual(['claude', 'codex', 'opencode']);
    expect(l.top[0].usd).toBe(35);
    expect(l.top[2]).toMatchObject({ quiet: true, share: 0 });
    // In tokens, every row is ranked by its tokens.
    expect(whereList(report(), 'agent', 'month', true).top.map((x) => x.key)).toEqual(['opencode', 'claude', 'codex']);
  });
  it('marks a share under one half as under 1%', () => {
    const agents = [row('claude', 999, 1), row('codex', 1, 1)];
    const l = whereList(report({ agents }), 'agent', 'month', false);
    expect(l.top[1]).toMatchObject({ pct: 0, tiny: true });
  });
  it('follows the range where the report has the figures, and says the period where it has not', () => {
    const hourly = { start: 0, hours: 24, agents: [], totals: [row('codex', 3, 30)], replies: [] };
    const daily = { start: 0, days: 90, agents: [{ key: 'claude', usd: Array(90).fill(1), tokens: Array(90).fill(10) }], replies: Array(90).fill(1) };
    const trend = { start: 0, days: 30, projects: [{ key: 'p1', usd: Array(30).fill(2), tokens: Array(30).fill(1) }, { key: '*', usd: Array(30).fill(1), tokens: Array(30).fill(1) }], agents: [] };
    const r = report({ hourly, daily, trend });
    expect(sourceOf(r, 'agent', 1)).toMatchObject({ period: 1 });
    expect(whereList(r, 'agent', 1, false).top[0].key).toBe('codex');
    const a30 = whereList(r, 'agent', 30, false);
    expect(a30).toMatchObject({ period: 30 });
    expect(a30.top[0].usd).toBe(30);
    expect(whereList(r, 'agent', 90, true).top[0].tokens).toBe(900);
    const p30 = whereList(r, 'project', 30, false);
    expect(p30.period).toBe(30);
    // The rest of the projects stays last.
    expect(p30.top.map((x) => x.key)).toEqual(['p1', '*']);
    expect(whereList(r, 'project', 90, false).period).toBe('month');
    expect(whereList(r, 'model', 1, false).period).toBe('month');
  });
  it('is empty where nothing was counted', () => {
    const l = whereList(report({ models: [] }), 'model', 'month', false);
    expect(l.top).toHaveLength(0);
    expect(l.more).toHaveLength(0);
  });
});

describe("the limits' quiet line (Sam's 110)", () => {
  it('names the agents that have said none, the rest counted past four', () => {
    expect(WR28.notYet(['Devin'])).toBe("Devin hasn't reported limits yet.");
    expect(WR28.notYet(['Devin', 'Muse', 'OpenCode'])).toBe("Devin, Muse and OpenCode haven't reported limits yet.");
    expect(WR28.notYet(['A', 'B', 'C', 'D', 'E', 'F'])).toBe("A, B, C and 3 more haven't reported limits yet.");
  });
});

describe("a budget in tokens in its field (Sam's 115)", () => {
  it('is short and saves back to the same number', () => {
    for (const n of [5_000_000, 1_500_000, 250_000, 2_000_000_000, 1_234_567, 999, 1_250])
      expect(parseTokens(tokenText(n))).toEqual({ kind: 'ok', tokens: n });
    expect(tokenText(5_000_000)).toBe('5M');
    expect(tokenText(1_500_000)).toBe('1.5M');
    expect(tokenText(1_234_567)).toBe('1234567');
    expect(tokenText(0)).toBe('');
  });
});

const ROOT = path.join(__dirname, '../src/lib');
const src = (f: string) => fs.readFileSync(path.join(ROOT, f), 'utf8');

describe('where each piece went (round 28)', () => {
  it('the budget card left the page; a quiet line leads to Settings → Spending', () => {
    const page = src('screens/spend/SpendMonth.svelte');
    expect(page).not.toMatch(/BudgetCard|<Budgets|BudgetEdit/);
    expect(page).toContain("app.openSettings('spending')");
    expect(page).toContain('WR28.budgetsIn');
    for (const f of ['SpendPlace.svelte', 'PSpend.svelte']) expect(src(`screens/spend/${f}`), f).not.toContain('BudgetEdit');
  });
  it('the limits are one row per agent, with no Left / Used switch on the page', () => {
    const lim = src('screens/spend/LimitsBlock.svelte');
    expect(lim).toContain('tightest(');
    expect(lim).toContain('<LimitRows');
    expect(lim).not.toContain('role="radiogroup"');
  });
  it('Settings sets the budgets in place: no pop-up, no step to pick a project', () => {
    const pane = src('screens/settings/Spending.svelte');
    expect(pane).toContain('<BudgetList');
    expect(pane).not.toMatch(/BudgetEdit|sp\.edit|pick: true/);
    const row = src('screens/spend/BudgetRow.svelte');
    expect(row).toContain('sp.setBudget(');
    expect(row).toContain('<input');
    expect(row).not.toMatch(/PSheet|SetPage|dialog/);
    expect(fs.existsSync(path.join(ROOT, 'screens/spend/BudgetEdit.svelte'))).toBe(false);
  });
});

const FILES = [
  'screens/spend/words-r28-spending.ts',
  'screens/spend/where.ts',
  'screens/spend/budget-text.ts',
  'screens/spend/WhereWent.svelte',
  'screens/spend/LimitsBlock.svelte',
  'screens/spend/SpendMonth.svelte',
  'screens/spend/RangeSwitch.svelte',
  'screens/spend/DayChart.svelte',
  'screens/spend/BudgetRow.svelte',
  'screens/spend/BudgetList.svelte',
  'screens/spend/spend-r28.css',
  'screens/spend/spend-r28-budgets.css',
  'screens/settings/Spending.svelte',
];
const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
const LITERALS = [
  /#[0-9a-fA-F]{3,8}\b(?![\w-])/,
  /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
  new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i'),
];
const strip = (s: string) =>
  s
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/(^|[^:])\/\/.*$/gm, '$1')
    .replace(/var\(--[a-z0-9-]+/gi, 'var(');

describe('no colour literal in the files this lane wrote (round 28)', () => {
  for (const f of FILES)
    it(f, () => {
      const lines = strip(src(f)).split('\n');
      const bad = lines.map((l, i) => [i + 1, l] as const).filter(([, l]) => LITERALS.some((r) => r.test(l)));
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
});
