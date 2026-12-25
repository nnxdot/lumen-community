// Round 28, lane spending (Sam's 110, way A of r28-notes/25-spending.html): what the calmer Spending page draws,
// worked out from the report the engine already sends (`spend.get`); pure, so it is tested apart from the page.
// One range drives the headline, the chart and the tokens line (the month so far, the last 24 hours, 30 or 90 days).
// "Where it went" is one list by agent, model or project, its top five and the rest folded under "Show N more". Each
// list follows the range where the report has the figures for it, and otherwise says the period it does cover:
// agents for every range (the month's rows, the hours, the 90 days by agent); projects for the month and the last 30
// days (the trend); models for the month. No engine change.
import type * as P from '../../protocol/types';
import { allTokens } from './unit.svelte';
import { combinedSum, dollars, outsideOf } from './outside';
import { foldRows, foldSeries, kindKey } from '../../agent-colour';

export type PageRange = 'month' | 1 | 30 | 90;
export type WhereBy = 'agent' | 'model' | 'project';

export interface WhereRow {
  key: string;
  lumenSubtotal?: boolean;
  messages?: number;
  partial?: boolean;
  usd: number;
  tokens: number;
  /** Where the source counts them (the month's rows and the hours do; the days by agent don't). */
  replies?: number;
  /** The whole sum where the source has it (in, out and cache for the row's tip). */
  sum?: P.SpendSum;
  /** Its bar: its figure over the biggest's, 0 to 1. */
  share: number;
  /** Its part of the whole, rounded; `tiny` when above 0 but under one half. */
  pct: number;
  tiny: boolean;
  /** In dollars, a row whose agents said tokens and no money: last, in tokens, with no bar. */
  quiet: boolean;
}
export interface WhereList {
  top: WhereRow[];
  more: WhereRow[];
  /** What the folded rows come to: dollars, or tokens where none of them said money (or the page is in tokens). */
  moreUsd: number;
  moreTokens: number;
  /** The period the list covers: the range, or the month where the report has no figures by that range. */
  period: PageRange;
}

const TOP = 5;
const zero: P.SpendSum = { usd: 0, input: 0, output: 0, cacheRead: 0, cacheWrite: 0, priced: 0, replies: 0 };

/** The sum the headline and the tokens line show for a range. */
export function lumenSum(r: P.SpendReport, range: PageRange): P.SpendSum {
  if (range === 'month') return r.month;
  // A partial report must never mix this month with a different outside range.
  if (!r.recent) return r.outside?.on ? zero : r.month;
  return range === 1 ? r.recent.day : range === 30 ? r.recent.days30 : r.recent.days90;
}

export function sumOf(r: P.SpendReport, range: PageRange): P.SpendSum {
  const own = lumenSum(r, range);
  const out = outsideOf(r, range);
  return out ? combinedSum(own, out.sum) : own;
}

/** The month's first day's place in `daily` (its days end today), or -1 where the month starts before them. */
export function monthFrom(r: P.SpendReport, daily = r.daily): number {
  if (!daily) return -1;
  return daily.days - (r.days.length || new Date(r.now).getDate());
}

/** How many days the month has: its days still to come are drawn as empty slots after today. */
export function monthLength(t: number): number {
  const d = new Date(t);
  return new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
}

type Raw = Omit<WhereRow, 'share' | 'pct' | 'tiny' | 'quiet'>;
const fromRow = (x: P.SpendRow): Raw => ({ key: x.key, usd: x.usd, tokens: allTokens(x), replies: x.replies, partial: x.replies > x.priced, sum: x });
const fromSeries = (s: P.SpendSeries, n: number): Raw => ({
  key: s.key,
  usd: Math.round(s.usd.slice(-n).reduce((a, x) => a + (x ?? 0), 0) * 1e6) / 1e6,
  tokens: s.tokens.slice(-n).reduce((a, x) => a + (x ?? 0), 0),
});

/** The rows a list starts from, and the period they cover. */
function lumenSource(r: P.SpendReport, by: WhereBy, range: PageRange): { rows: Raw[]; period: PageRange } {
  if (by === 'agent') {
    if (range === 1 && r.hourly) return { rows: foldRows(r.hourly.totals).map(fromRow), period: 1 };
    if ((range === 30 || range === 90) && r.daily) return { rows: foldSeries(r.daily.agents).map((s) => fromSeries(s, range)), period: range };
    return { rows: foldRows(r.agents).map(fromRow), period: 'month' };
  }
  if (by === 'project' && range === 30 && r.trend && r.trend.days >= 30) return { rows: r.trend.projects.map((s) => fromSeries(s, 30)), period: 30 };
  return { rows: (by === 'project' ? r.projects : r.models).map(fromRow), period: 'month' };
}

export function sourceOf(r: P.SpendReport, by: WhereBy, range: PageRange): { rows: Raw[]; period: PageRange } {
  const own = lumenSource(r, by, range);
  const out = outsideOf(r, range);
  if (by === 'project' || !out) return own;
  const period = range;
  const extra = by === 'agent' ? out.agents : out.models;
  if (!extra.length && !out.sum.replies) return own;

  // Only the month has Lumen model rows. Keep the selected range's Lumen
  // amount together when the engine cannot attribute it to individual models.
  const grouped = own.period !== period;
  const rows = new Map((grouped ? [] : own.rows).map((x) => [x.key, x]));
  for (const x of extra) {
    const key = by === 'agent' ? kindKey(x.key) : x.key;
    const prev = rows.get(key);
    const sum = prev && !prev.sum ? undefined : combinedSum(prev?.sum ?? zero, x);
    rows.set(key, {
      key,
      sum,
      usd: dollars(prev?.usd ?? 0, x.usd),
      tokens: (prev?.tokens ?? 0) + allTokens(x),
      replies: prev?.replies ?? (prev ? undefined : 0),
      messages: (prev?.messages ?? 0) + x.replies,
      partial: prev?.partial || x.unpriced > 0 || x.worked > 0,
    });
  }
  const result = [...rows.values()];
  if (grouped) {
    const sum = lumenSum(r, period);
    result.push({ ...fromRow({ ...sum, key: '' }), lumenSubtotal: true });
  }
  return { rows: result, period };
}

/** A list ranked by dollars (rows that said only tokens after them, in tokens) or by tokens; its top five and the rest. */
export function whereList(r: P.SpendReport, by: WhereBy, range: PageRange, tokens: boolean, top = TOP): WhereList {
  const { rows, period } = sourceOf(r, by, range);
  const v = (x: Raw) => (tokens ? x.tokens : x.usd);
  const live = rows.filter((x) => x.usd > 0 || x.tokens > 0);
  // The rest (`*`) is always last, whatever it comes to.
  const rest = (x: Raw) => Number(x.key === '*');
  const ranked = live.filter((x) => v(x) > 0).sort((a, b) => rest(a) - rest(b) || v(b) - v(a) || b.tokens - a.tokens);
  const quiet = tokens ? [] : live.filter((x) => !(x.usd > 0)).sort((a, b) => rest(a) - rest(b) || b.tokens - a.tokens);
  const big = Math.max(1e-9, ...ranked.map(v));
  const all = Math.max(1e-9, ranked.reduce((t, x) => t + v(x), 0));
  const out: WhereRow[] = [
    ...ranked.map((x) => {
      const p = (v(x) / all) * 100;
      return { ...x, share: v(x) / big, pct: Math.round(p), tiny: p > 0 && p < 0.5, quiet: false };
    }),
    ...quiet.map((x) => ({ ...x, share: 0, pct: 0, tiny: false, quiet: true })),
  ];
  // Never fold one row alone: "Show 1 more" is a row's height for a row.
  const cut = out.length <= top + 1 ? out.length : top;
  const more = out.slice(cut);
  const moreUsd = Math.round(more.reduce((t, x) => t + x.usd, 0) * 1e6) / 1e6;
  const moreTokens = more.reduce((t, x) => t + x.tokens, 0);
  return { top: out.slice(0, cut), more, moreUsd, moreTokens, period };
}
