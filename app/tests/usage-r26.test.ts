// Round 26, lane usage: every limit's own reset (Sam's 37) and the one Spending page (Sam's 28). The rows' words from
// each window's own time; the range of the page; that the five pages and their list are gone and what they held is
// on the one page; and that the files this lane wrote carry no colour of their own (docs/THEMES.md).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { resetOf, rowLabel, WR26 } from '../src/lib/words-r26-usage';
import { rangeOf, spendView } from '../src/lib/screens/spend/unit.svelte';
import type { SpendReport, UsageWindow } from '../src/lib/protocol/types';

const M = 60_000,
  H = 60 * M,
  D = 24 * H;
// A Wednesday at 10:00, local time.
const now = new Date(2026, 11, 2, 10, 0).getTime();
const win = (name: UsageWindow['name'], resetsAt?: number, over: Partial<UsageWindow> = {}): UsageWindow => ({ name, usedPct: 30, ...(resetsAt ? { resetsAt } : {}), ...over });
const clock = (t: number) => new Date(t).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
const wday = (t: number) => new Date(t).toLocaleDateString(undefined, { weekday: 'short' });

describe("each limit's own reset (Sam's 37)", () => {
  it('says how long when it is close: within an hour for 5 hours, within a day for a week or a month', () => {
    expect(resetOf(win('5h', now + 42 * M), 58, now)).toBe('resets in 42 m');
    expect(resetOf(win('week', now + 7 * H + 56 * M), 2, now)).toBe('resets in 7 h 56 m');
    expect(resetOf(win('month', now + 3 * H), 50, now)).toBe('resets in 3 h 00 m');
  });
  it('says when otherwise: the time today, the day and time within six days, the date beyond', () => {
    const at5 = now + 3 * H + 32 * M;
    expect(resetOf(win('5h', at5), 42, now)).toBe(`resets ${clock(at5)}`);
    const fri = now + 2 * D + 5 * H + 32 * M;
    expect(resetOf(win('week', fri), 78, now)).toBe(`resets ${wday(fri)} ${clock(fri)}`);
    const far = now + 20 * D;
    expect(resetOf(win('month', far), 90, now)).toMatch(/^resets \S+ \S+$/);
    expect(resetOf(win('month', far), 90, now)).not.toContain(':');
  });
  it('a window not begun starts when you use it; one used up is out until its reset; nothing known says nothing', () => {
    // Nothing used and no reset (Claude Code's unused window), or a reset a whole window from when it was read.
    expect(resetOf(win('5h', undefined, { usedPct: 0 }), 100, now)).toBe(WR26.notStarted);
    expect(resetOf(win('5h', now - H + 5 * H, { usedPct: 0 }), 100, now, now - H)).toBe(WR26.notStarted);
    expect(resetOf(win('week', now + 7 * D, { usedPct: 0 }), 100, now, now)).toBe(WR26.notStarted);
    // Nothing used, but the window runs: its reset.
    expect(resetOf(win('5h', now + 2 * H, { usedPct: 0 }), 100, now, now)).toBe(`resets ${clock(now + 2 * H)}`);
    expect(resetOf(win('week', now + 3 * H, { usedPct: 100 }), 0, now)).toBe(`out until ${clock(now + 3 * H)}`);
    expect(resetOf(win('week', now - M), 40, now)).toBeNull();
    // Read the day before, its reset since come: it says so, not nothing (her pop-up's 5 hours).
    expect(resetOf(win('5h', now - 3 * H), 42, now, now - D)).toBe(WR26.resetSince);
    expect(resetOf(win('week'), 40, now)).toBeNull();
  });
  it('labels each row by its window, a model\'s own week by the model', () => {
    expect([rowLabel(win('5h')), rowLabel(win('week')), rowLabel(win('month'))]).toEqual(['5 hours', 'Week', 'Month']);
    expect(rowLabel(win('week', undefined, { model: 'opus' }))).toBe('Opus');
    // A group's window is under its group's name, so by its length.
    expect(rowLabel(win('5h', undefined, { model: 'Gemini Models', group: 'Gemini Models' }))).toBe('5 hours');
  });
  it('the pop-up and Spending draw the same rows', () => {
    const view = src('screens/UsageView.svelte');
    const limits = src('screens/spend/LimitsBlock.svelte');
    for (const s of [view, limits]) expect(s).toContain('<LimitRows');
    // The old line of meters and the one line of resets are gone from the pop-up.
    expect(view).not.toContain('class="uvm"');
    expect(view).not.toContain('r.resets');
  });
});

describe("one Spending page (Sam's 28)", () => {
  const report = (hourly: boolean) => ({ hourly: hourly ? { start: 0, hours: 24, agents: [], totals: [], replies: [] } : undefined }) as unknown as SpendReport;
  it('shows 24 hours only where the engine sends the hours', () => {
    spendView.range = 1;
    expect(rangeOf(report(true))).toBe(1);
    expect(rangeOf(report(false))).toBe(30);
    spendView.range = 90;
    expect(rangeOf(report(false))).toBe(90);
    spendView.range = 30;
  });
  // Round 28 (Sam's 110, way A): the range moved onto the page, over the headline and chart it drives.
  it('has no list of pages: the place is one page with $ / Tokens in its bar and the range on the page', () => {
    const place = src('screens/spend/SpendPlace.svelte');
    expect(place).not.toContain('spnav');
    expect(place).not.toMatch(/show=\{/);
    expect(place).toContain('<UnitSwitch');
    expect(place).toContain('<ListFoot');
    expect(src('screens/spend/SpendMonth.svelte')).toContain('<RangeSwitch');
  });
  // Round 28 (Sam's 110 and 115): projects, agents and models are one Where it went card; the budgets are set in
  // Settings → Spending, with a line to them at the page's foot.
  it('keeps what the five pages showed: projects, agents and models, the limits, the budgets, the chart and tokens', () => {
    const page = src('screens/spend/SpendMonth.svelte');
    for (const s of ['<WhereWent', '<LimitsBlock', 'chart()', '<DayChart', 's28tl', "openSettings('spending')"]) expect(page, s).toContain(s);
    const where = src('screens/spend/WhereWent.svelte');
    for (const s of ["'agent'", "'model'", "'project'", '<TrendBars']) expect(where, s).toContain(s);
    expect(src('screens/settings/Spending.svelte')).toContain('<BudgetList');
  });
});

const ROOT = path.join(__dirname, '../src/lib');
const src = (f: string) => fs.readFileSync(path.join(ROOT, f), 'utf8');
const FILES = [
  'words-r26-usage.ts',
  'screens/usage-rows.css',
  'screens/usage-view.css',
  'screens/UsageView.svelte',
  'screens/spend/LimitRows.svelte',
  'screens/spend/LimitsBlock.svelte',
  'screens/spend/RangeSwitch.svelte',
  'screens/spend/SpendMonth.svelte',
  'screens/spend/SpendPlace.svelte',
  'screens/spend/Spending.svelte',
  'screens/spend/PSpend.svelte',
  'screens/spend/spend-r26.css',
];
const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
const LITERALS = [
  /#[0-9a-fA-F]{3,8}\b(?![\w-])/,
  /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
  new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i'),
];
// A token's own name ("var(--color-red)") is no colour of the file's.
const strip = (s: string) =>
  s
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/(^|[^:])\/\/.*$/gm, '$1')
    .replace(/var\(--[a-z0-9-]+/gi, 'var(');

describe('no colour literal in the files this lane wrote (round 26)', () => {
  for (const f of FILES)
    it(f, () => {
      const lines = strip(src(f)).split('\n');
      const bad = lines.map((l, i) => [i + 1, l] as const).filter(([, l]) => LITERALS.some((r) => r.test(l)));
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
});

describe("the chart's empty bars (round 26)", () => {
  // inbox.css's global `.zero` (inbox zero: a padded column) made each empty bar 48 px wide, and the chosen empty hour
  // (24 hours, "Now" with nothing yet) covered the axis' figures beside the plot.
  it('are not named zero, which the inbox styles', () => {
    const chart = src('screens/spend/DayChart.svelte');
    expect(chart).not.toMatch(/class:zero\b|class="[^"]*\bzero\b/);
    expect(chart).toContain('class:dz={!total}');
    expect(src('screens/spend/spend-r13.css')).toContain('.dcb.dz .dcst');
  });
});
