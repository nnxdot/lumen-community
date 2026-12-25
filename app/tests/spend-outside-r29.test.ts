import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import type { OutsideRow, OutsideSum, SpendOutside, SpendReport, SpendSum } from '../src/lib/protocol/types';
import { App } from '../src/lib/state/app.svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { check } from '../src/lib/protocol/schema';
import { SPEND_METHODS } from '../src/lib/protocol/schema-spend';
import { sumOf, whereList } from '../src/lib/screens/spend/where';
import { paneDays, sparkline } from '../src/lib/screens/spend/spend-pane';
import { allTokens, unitOf } from '../src/lib/screens/spend/unit.svelte';
import { chartOf, rangeOfOutside } from '../src/lib/screens/spend/outside';
import { WR29 } from '../src/lib/screens/spend/words-r29-spending';

const zero: SpendSum = { usd: 0, replies: 0, priced: 0, input: 0, output: 0, cacheRead: 0, cacheWrite: 0 };
const osum = (o: Partial<OutsideSum>): OutsideSum => ({ ...zero, worked: 0, unpriced: 0, ...o });
const orow = (key: string, o: Partial<OutsideSum>): OutsideRow => ({ key, ...osum(o) });
const now = new Date(2026, 11, 10, 10).getTime();
const empty = { sum: osum({}), agents: [], models: [] };

function outside(over: Partial<SpendOutside> = {}): SpendOutside {
  return {
    on: true,
    sources: [
      { agent: 'claude', files: 12, money: false },
      { agent: 'pi', files: 2, money: true },
    ],
    month: {
      sum: osum({ usd: 1.5, worked: 10, replies: 40, priced: 3, unpriced: 2, input: 5_000, output: 900 }),
      agents: [orow('claude', { worked: 10, replies: 30, input: 4_000 }), orow('pi', { usd: 1.5, replies: 3, priced: 3, input: 900 })],
      models: [
        orow('claude-sonnet-4-5', { worked: 6, input: 100 }),
        orow('gpt-5-codex', { worked: 2, input: 100 }),
        orow('m3', { worked: 1, input: 100 }),
        orow('m4', { worked: 0.5, input: 100 }),
        orow('m5', { usd: 0.4, input: 100 }),
        orow('m6', { usd: 0.3, input: 100 }),
        orow('claude-opus-5-5', { unpriced: 2, input: 9_999 }),
      ],
    },
    day: empty,
    days30: { ...empty, sum: osum({ input: 7 }) },
    days90: empty,
    daily: { start: 0, days: 90, agents: [], replies: Array(90).fill(0) },
    hourly: { start: 0, hours: 24, agents: [], totals: [], replies: Array(24).fill(0) },
    ...over,
  };
}

function report(o?: SpendOutside): SpendReport {
  return {
    start: new Date(2026, 11, 1).getTime(),
    end: new Date(2027, 0, 1).getTime(),
    now,
    month: zero,
    today: zero,
    days: [],
    projects: [],
    agents: [],
    models: [],
    threads: [],
    budgets: [],
    ...(o ? { outside: o } : {}),
  };
}

describe('Outside usage in Spending', () => {
  it('shows outside dollars even when the local month has only tokens', () => {
    const r = report(outside());
    r.month = { ...zero, replies: 2, input: 200 };
    r.days = [0, 1].map(day => ({ ...zero, day }));
    r.daily = {start: 0, days: 2, replies: [1, 1], agents: [{key:'codex', tokens:[100,100], usd:[0,0]}]};
    r.outside!.daily = {start: 0, days: 2, replies: [10, 30], agents: [{key:'claude', tokens:[20,80], usd:[1.5,10]}]};
    expect(unitOf(r)).toBe('usd');
    expect(paneDays(r, 'month', false).days.map(d=>d.total)).toEqual([1.5,10]);
    expect(paneDays(r, 'month', true).days.map(d=>d.total)).toEqual([120,180]);
    expect(sparkline(r, false)).not.toBe('');
    r.outside!.on = false;
    expect(unitOf(r)).toBe('tokens');
    expect(paneDays(r, 'month', false).top).toBe(0);
  });

  it('ignores stale outside data when disabled and supports older reports', () => {
    for (const r of [report(), report(outside({ on: false }))]) {
      expect(sumOf(r, 'month')).toEqual(zero);
      expect(whereList(r, 'agent', 'month', false).top).toEqual([]);
      expect(chartOf(r)).toBeUndefined();
      expect(chartOf(r, true)).toBeUndefined();
    }
  });

  it.each(['month', 1, 30, 90] as const)('combines only the selected range (%s), once', (range) => {
    const o = outside();
    const r = report(o);
    const own = { ...zero, usd: 2, input: 20, replies: 1, priced: 1 };
    const agent = { ...own, key: 'claude~work' };
    r.month = own;
    r.recent = { day: own, days30: own, days90: own };
    r.agents = [agent];
    r.models = [{ ...own, key: 'm' }];
    r.projects = [{ ...own, key: 'p' }];
    r.budgets = [{ usd: 5, spent: 2, level: 'ok' }];
    r.hourly = { ...o.hourly, totals: [agent] };
    r.daily = { ...o.daily, agents: [{ key: agent.key, usd: [2], tokens: [20] }] };
    const sum = osum({ usd: 1, worked: 3, replies: 3, priced: 1, unpriced: 1, input: 10, output: 5, cacheRead: 50, cacheWrite: 2 });
    const part = { sum, agents: [orow('claude', sum)], models: [orow('m', sum)] };
    if (range === 'month') o.month = part;
    else if (range === 1) o.day = part;
    else if (range === 30) o.days30 = part;
    else o.days90 = part;
    expect(rangeOfOutside(o, range)).toBe(part);
    const before = structuredClone(r);
    expect(sumOf(r, range)).toMatchObject({ usd: 3, replies: 4, priced: 2, input: 30, output: 5, cacheRead: 50, cacheWrite: 2 });
    expect(allTokens(sumOf(r, range))).toBe(87);
    for (const tokens of [false, true]) {
      const agents = whereList(r, 'agent', range, tokens);
      expect(agents.top).toMatchObject([{ key: 'claude', usd: 3, tokens: 87, partial: true, pct: 100 }]);
      const models = whereList(r, 'model', range, tokens);
      expect(models.period).toBe(range);
      if (range === 'month') expect(models.top).toMatchObject([{ key: 'm', usd: 3, tokens: 87 }]);
      else expect(models.top).toMatchObject(tokens ? [{ key: 'm', usd: 1, tokens: 67 }, { lumenSubtotal: true, usd: 2, tokens: 20 }] : [{ lumenSubtotal: true, usd: 2, tokens: 20 }, { key: 'm', usd: 1, tokens: 67 }]);
      expect(whereList(r, 'project', range, tokens).top).toMatchObject([{ key: 'p', usd: 2, tokens: 20 }]);
    }
    expect(r).toEqual(before);
  });

  it.each([false, true])('aligns and folds chart slots without adding estimates again (hourly %s)', (hourly) => {
    const step = hourly ? 3_600_000 : 86_400_000;
    const o = outside();
    const r = report(o);
    const base = { start: 0, replies: [1, 0], agents: [{ key: 'pi~1', usd: [1, 2], tokens: [10, 20] }] };
    const extra = { start: step, replies: [3], agents: [{ key: 'pi', usd: [4], tokens: [40] }] };
    r.daily = { ...base, days: 2 };
    r.hourly = { ...base, hours: 2, totals: [] };
    o.daily = { ...extra, days: 1 };
    o.hourly = { ...extra, hours: 1, totals: [] };
    expect(chartOf(r, hourly)).toMatchObject({ replies: [1, 3], messages: [0, 3], agents: [{ key: 'pi', usd: [1, 6], tokens: [10, 60] }] });
    o.on = false;
    expect(chartOf(r, hourly)?.agents[0].usd).toEqual([1, 2]);
  });

  it('never mixes a partial report’s monthly totals into another range', () => {
    const r = report(outside());
    r.month = { ...zero, usd: 10 };
    expect(sumOf(r, 30)).toMatchObject({ usd: 0, input: 7 });
    expect(sumOf(r, 'month').usd).toBe(11.5);
  });

  it('ranks outside-only models and keeps unpriced usage in tokens', () => {
    const r = report(outside());
    expect(sumOf(r, 'month').usd).toBe(1.5);
    const v = whereList(r, 'model', 'month', false);
    expect(v.top.map((x) => x.key)).toEqual(['m5', 'm6', 'claude-opus-5-5', 'claude-sonnet-4-5', 'gpt-5-codex']);
    expect(v.more.map((x) => [x.key, x.quiet])).toEqual([['m3', true], ['m4', true]]);
    expect(whereList(r, 'model', 'month', true).top[0]).toMatchObject({ key: 'claude-opus-5-5', quiet: false, tokens: 9_999 });
    expect(WR29.counts(1, 2)).toBe('3 replies');
    expect(WR29.switchText).toContain('linked computers');
    expect(WR29.found([WR29.foundOne('Codex', 1)])).toBe('Found Codex (1 file).');
  });
});

describe("the MockEngine's outside Lumen", () => {
  it('sends it with the report, as the protocol says, and keeps the switch', async () => {
    const e = new MockEngine(world('demo'), { still: true, speed: 0 });
    await new App(e).connect();
    const r = await e.call('spend.get', {});
    expect(check(SPEND_METHODS['spend.get']!.reply, r, true)).toEqual([]);
    expect(r.outside?.on).toBe(true);
    expect(r.outside!.days90.sum.replies).toBeGreaterThan(0);
    expect(r.outside!.month.agents.map((x) => x.key)).toContain('codex');
    const off = await e.call('spend.outside', { on: false });
    expect(check(SPEND_METHODS['spend.outside']!.reply, off, true)).toEqual([]);
    const r2 = await e.call('spend.get', {});
    expect(r2.outside?.on).toBe(false);
    expect(check(SPEND_METHODS['spend.get']!.reply, r2, true)).toEqual([]);
    await e.call('spend.outside', { on: true });
    expect((await e.call('spend.get', {})).outside?.on).toBe(true);
  });
});

describe('the files this lane wrote take every colour from the theme', () => {
  it('has no hex, rgb, hsl or named colour of its own', () => {
    const dir = path.resolve(__dirname, '../src/lib/screens/spend');
    for (const f of ['SpendMonth.svelte', 'WhereWent.svelte', 'DayChart.svelte', 'outside.ts', 'words-r29-spending.ts']) {
      const text = fs.readFileSync(path.join(dir, f), 'utf8');
      expect(text, f).not.toMatch(/#[0-9a-fA-F]{3,8}\b|\brgba?\(|\bhsla?\(|:\s*(white|black|red|blue|green|gray|grey)\b/);
    }
  });
});
