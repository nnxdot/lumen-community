// r24-usage: each agent kind's colour (from its logo, through the theme's tokens, 3:1 on every ground in light and
// dark), every instance folded into one entry (legend, chart, By agent, totals), Spending's 24 hours by the hour from
// the report's `hourly` (an older engine's report has none: no 24 hours), and Settings → Agents' columns with the
// version last.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import type * as P from '../src/lib/protocol/types';
import { AGENT_KINDS, agentColour, agentKind, foldRows, foldSeries, kindKey } from '../src/lib/agent-colour';
import { hourlyOf } from '../src/lib/screens/spend/hourly';
import { paneDays } from '../src/lib/screens/spend/spend-pane';
import { check } from '../src/lib/protocol/schema';
import { SPEND_METHODS } from '../src/lib/protocol/schema-spend';

const SRC = path.join(__dirname, '../src/lib');
const css = fs.readFileSync(path.join(SRC, 'styles/dark.css'), 'utf8');
const lightBlock = css.slice(css.indexOf(':root {'), css.indexOf('}', css.indexOf(':root {')));
const darkStart = css.indexOf(":root[data-theme='dark'] {");
const darkBlock = css.slice(darkStart, css.indexOf('\n}', darkStart));
const tokenIn = (block: string, name: string) => block.match(new RegExp(`--color-${name}:\\s*([^;]+);`))?.[1].trim();
const lumen = JSON.parse(fs.readFileSync(path.join(SRC, 'theme/builtin/lumen.json'), 'utf8'));
const lum = (h: string) => {
  const c = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};
const cr = (a: string, b: string) => {
  const [x, y] = [lum(a), lum(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
};
// Next's grounds a chart and a row sit on (faces.ts's lists: the paper, raised paper, list and a selected row; dark's
// card, pop-up, selected row and toolbar).
const LIGHT_GROUNDS = ['#fbfaf7', '#ffffff', '#eeebe4', '#d9ebe5'];
const DARK_GROUNDS = ['#1e1d1b', '#292724', '#19332d', '#2e2c29'];

/** A token's value in a mode, following `var(--color-…)` to the token it names in Next's own theme (lumen.json). */
function value(mode: 'light' | 'dark', name: string): string {
  const own = mode === 'dark' ? (tokenIn(darkBlock, name) ?? tokenIn(lightBlock, name)) : tokenIn(lightBlock, name);
  expect(own, `${name} in ${mode}`).toBeTruthy();
  const ref = own!.match(/^var\(--color-([a-z0-9-]+)\)$/);
  if (!ref) return own!;
  const v = lumen.modes[mode][ref[1]];
  expect(v, `${ref[1]} in ${mode} of lumen.json`).toMatch(/^#[0-9a-f]{6}$/i);
  return v;
}

describe('one colour per agent kind (item 13)', () => {
  it('every kind, and instances, ACP agents, the Demo agent and the rest', () => {
    expect(agentKind('claude')).toBe('claude');
    expect(agentKind('claude~2')).toBe('claude');
    expect(agentKind('claude~api')).toBe('claude');
    expect(agentKind('codex~work')).toBe('codex');
    for (const k of ['antigravity', 'muse', 'opencode', 'cursor', 'devin', 'pi'] as const) expect(agentKind(k)).toBe(k);
    expect(agentKind('fake')).toBe('demo');
    expect(agentKind('acp:goose')).toBe('other');
    expect(agentKind(undefined)).toBe('other');
    expect(agentColour('claude~2')).toBe('var(--color-sp-claude)');
    expect(agentColour('codex')).toBe('var(--color-sp-codex)');
    expect(agentColour('*')).toBe('var(--color-spr)');
  });

  it('Claude Code is orange and Codex blue, a coloured logo follows its own colour, a black or white one has its own', () => {
    expect(tokenIn(lightBlock, 'sp-claude')).toBe('var(--color-ag-claude)');
    expect(tokenIn(lightBlock, 'sp-codex')).toBe('var(--color-ag-codex)');
    const hue = (h: string) => {
      const [r, g, b] = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255);
      const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
      const x = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
      return (x * 60 + 360) % 360;
    };
    for (const mode of ['light', 'dark'] as const) {
      const claude = hue(value(mode, 'sp-claude'));
      const codex = hue(value(mode, 'sp-codex'));
      expect(claude, `orange in ${mode}`).toBeGreaterThan(10);
      expect(claude).toBeLessThan(40);
      expect(codex, `blue in ${mode}`).toBeGreaterThan(200);
      expect(codex).toBeLessThan(240);
    }
    // No two kinds share a colour, in either mode.
    for (const mode of ['light', 'dark'] as const) {
      const all = AGENT_KINDS.map((k) => value(mode, `sp-${k}`).toLowerCase());
      expect(new Set(all).size, mode).toBe(all.length);
    }
  });

  it('each 3:1 or more on every ground, light and dark', () => {
    for (const k of AGENT_KINDS) {
      for (const g of LIGHT_GROUNDS) expect(cr(value('light', `sp-${k}`), g), `${k} on ${g}`).toBeGreaterThanOrEqual(3);
      for (const g of DARK_GROUNDS) expect(cr(value('dark', `sp-${k}`), g), `${k} on ${g}`).toBeGreaterThanOrEqual(3);
    }
  });
});

const sum = (x: Partial<P.SpendSum> = {}): P.SpendSum => ({ usd: 0, replies: 0, priced: 0, input: 0, output: 0, cacheRead: 0, cacheWrite: 0, ...x });

describe('one entry per agent (item 13)', () => {
  it('rows: every instance summed into its agent, in the order of the first', () => {
    const rows: P.SpendRow[] = [
      { key: 'claude', ...sum({ usd: 1.5, replies: 3, priced: 3, input: 10 }) },
      { key: 'opencode', ...sum({ usd: 1, replies: 1, priced: 1 }) },
      { key: 'claude~2', ...sum({ usd: 0.25, replies: 2, priced: 2, input: 5 }) },
      { key: 'claude~api', ...sum({ usd: 0.1, replies: 1, priced: 1, output: 7 }) },
      { key: 'acp:goose', ...sum({ replies: 1, input: 1 }) },
    ];
    const f = foldRows(rows);
    expect(f.map((r) => r.key)).toEqual(['claude', 'opencode', 'acp:goose']);
    expect(f[0]).toEqual({ key: 'claude', ...sum({ usd: 1.85, replies: 6, priced: 6, input: 15, output: 7 }) });
    expect(rows[0].usd).toBe(1.5);
    expect(kindKey('*')).toBe('*');
  });

  it('series: every instance summed day by day, the rest last', () => {
    const s = foldSeries([
      { key: '*', usd: [1, 0], tokens: [1, 0] },
      { key: 'claude~2', usd: [0.5, 0.25], tokens: [5, 6] },
      { key: 'codex', usd: [0, 0], tokens: [9, 9] },
      { key: 'claude', usd: [1, 1], tokens: [1, 1] },
    ]);
    expect(s.map((x) => x.key)).toEqual(['claude', 'codex', '*']);
    expect(s[0]).toEqual({ key: 'claude', usd: [1.5, 1.25], tokens: [6, 7] });
  });

  it("Settings' Spending pane folds them too", () => {
    const r = report({ daily: { start: new Date(2026, 11, 3).getTime(), days: 3, agents: [{ key: 'claude', usd: [1, 0, 2], tokens: [1, 1, 1] }, { key: 'claude~2', usd: [0, 1, 1], tokens: [0, 1, 1] }], replies: [1, 1, 2] } });
    const pd = paneDays(r, 'week', false);
    expect(pd.totals).toEqual([{ key: 'claude', v: 5 }]);
    expect(pd.days.at(-1)?.parts).toEqual([{ key: 'claude', v: 3 }]);
  });
});

function report(x: Partial<P.SpendReport> = {}): P.SpendReport {
  const now = Date.UTC(2026, 11, 5, 12, 30);
  return { start: 0, end: 0, now, month: sum(), today: sum(), days: [{ day: 0, ...sum() }], projects: [], agents: [], models: [], threads: [], budgets: [], ...x };
}

describe('24 hours by the hour (item 14)', () => {
  const H = 3_600_000;
  const start = Date.UTC(2026, 11, 4, 12);
  const hourly: P.SpendHourly = {
    start,
    hours: 25,
    agents: [
      { key: 'claude', usd: Array.from({ length: 25 }, (_, i) => (i === 24 ? 2 : 0)), tokens: Array(25).fill(1) },
      { key: 'claude~2', usd: Array.from({ length: 25 }, (_, i) => (i === 24 ? 1 : 0)), tokens: Array(25).fill(0) },
      { key: 'codex', usd: Array(25).fill(0), tokens: Array.from({ length: 25 }, (_, i) => (i === 3 ? 500 : 0)) },
    ],
    totals: [
      { key: 'claude', ...sum({ usd: 2, replies: 2, priced: 2, input: 25 }) },
      { key: 'claude~2', ...sum({ usd: 1, replies: 1, priced: 1 }) },
      { key: 'codex', ...sum({ replies: 1, input: 500 }) },
    ],
    replies: Array.from({ length: 25 }, (_, i) => (i === 24 ? 3 : i === 3 ? 1 : 0)),
  };

  it('an engine before it sends none: no 24 hours', () => {
    expect(hourlyOf(report())).toBeUndefined();
    expect(hourlyOf(report({ hourly: { ...hourly, hours: 0 } }))).toBeUndefined();
  });

  it('a bar an hour from its start, one entry per agent, each agent’s whole 24 hours for By agent', () => {
    const v = hourlyOf(report({ hourly }))!;
    expect(v.start).toBe(start);
    expect(v.days).toBe(25);
    expect(v.replies.reduce((a, b) => a + b, 0)).toBe(4);
    expect(v.agents.map((s) => s.key)).toEqual(['claude', 'codex']);
    expect(v.agents[0].usd[24]).toBe(3);
    expect(v.totals.map((t) => [t.key, t.usd, t.replies])).toEqual([
      ['claude', 3, 3],
      ['codex', 0, 1],
    ]);
    expect(start + 24 * H).toBe(Date.UTC(2026, 11, 5, 12));
  });

  it("the report's runtime check takes it, and one without it", () => {
    const c = SPEND_METHODS['spend.get']!.reply;
    expect(check(c, report({ hourly }), true)).toEqual([]);
    expect(check(c, report(), true)).toEqual([]);
    expect(check(c, report({ hourly: { ...hourly, totals: undefined as unknown as P.SpendRow[] } }), true).length).toBeGreaterThan(0);
  });

  it('the mock engine sends it as the engine does', async () => {
    const { MockEngine } = await import('../src/lib/engine/mock/MockEngine');
    const { world } = await import('../src/lib/engine/mock/sets');
    const { App } = await import('../src/lib/state/app.svelte');
    const eng = new MockEngine(world('demo'), { still: true, speed: 0 });
    await new App(eng).connect();
    const r = (await eng.call('spend.get', {})) as P.SpendReport;
    expect(r.hourly).toBeTruthy();
    const h = r.hourly!;
    expect(h.hours === 24 || h.hours === 25).toBe(true);
    expect(h.agents.every((s) => !s.key.includes('~') && s.usd.length === h.hours)).toBe(true);
    expect(h.totals.map((t) => t.key)).toEqual(h.agents.map((s) => s.key));
    expect(h.replies.reduce((a, b) => a + b, 0)).toBe(h.totals.reduce((a, t) => a + t.replies, 0));
    expect(h.totals.reduce((a, t) => a + t.replies, 0)).toBe(r.recent?.day.replies);
  });
});

describe("Settings → Agents: the version last (item 11)", () => {
  const line = fs.readFileSync(path.join(SRC, 'agents-there/AgentLine.svelte'), 'utf8');
  const markup = line.slice(line.indexOf('</script>'));
  // Round 26 (Sam's 27): the key went into the columns: Sign in… takes the limit's place, an update sits under the
  // version. The order is the agent, the limit left, the version, then ›.
  it('on a computer: the agent, then the limit left (or Sign in…), then the version, then ›', () => {
    const w = markup.indexOf('class="avl-w"');
    const left = markup.indexOf('class="avl-left"');
    const ver = markup.indexOf('class="avl-ver"');
    const chev = markup.indexOf('chevron-right');
    expect(w).toBeGreaterThan(0);
    expect(w).toBeLessThan(left);
    expect(left).toBeLessThan(ver);
    expect(ver).toBeLessThan(chev);
    const leftPart = markup.slice(left, ver);
    expect(leftPart).toMatch(/WAV\.signIn/);
    expect(leftPart).toMatch(/<AgentLeft agentId=\{a\.id\} bar lowest \/>/);
  });
  it('a row with no limit keeps the version where the others have it: the columns are fixed widths always drawn', () => {
    const cssText = fs.readFileSync(path.join(SRC, 'agents-there/agentsview-r26.css'), 'utf8');
    expect(cssText).toMatch(/grid-template-columns: 28px minmax\(0, 1fr\) \d+px \d+px 16px;/);
    expect(cssText).toMatch(/grid-template-areas: 'mk w left ver chev';/);
    expect(markup).toMatch(/<span class="avl-left">\{#if/);
  });
  it('on a narrow list (a phone, the Fold, a short window): the agent, then the limit and the version under it', () => {
    const cssText = fs.readFileSync(path.join(SRC, 'agents-there/agentsview-r26.css'), 'utf8');
    const narrow = cssText.slice(cssText.indexOf('@container avlist'));
    expect(narrow).toMatch(/'mk w w chev'\s*'\. left ver chev'/);
  });
});
