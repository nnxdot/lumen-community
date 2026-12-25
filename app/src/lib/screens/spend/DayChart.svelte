<script lang="ts">
  import { inspect } from './inspect';
  // Round 13 (computer-spending.png): This month's one chart: a bar a day for the last 30 or 90 days, stacked by agent
  // (the biggest six over those days each in its colour, the rest together), in dollars or tokens by the page's switch.
  // The chosen day (today at first) is lit with its figure over it; a line under the chart names it, its replies and
  // its biggest two agents. A pointer over a bar, a tap or the arrow keys choose another. Nothing moves by itself.
  // r24-usage: each agent in its own colour (lib/agent-colour.ts, from its logo), one entry per agent (the series come
  // folded); `hourly` draws the last 24 hours a bar an hour (the report's `hourly`), the same way.
  // Round 28 (Sam's 110, way A): the month so far (`month`): its days from the first, then the days still to come as
  // empty slots up to its last, so a bar is a day's width; marked under it by its first day, today and its last day.
  import type { SpendChart } from './outside';
  import type * as P from '../../protocol/types';
  import { tok, usd } from './words-spend';
  import { WSP13 } from './words-spend-r13';
  import { WU24 } from './words-r24-usage';
  import { agentColour } from '../../agent-colour';

  let {
    daily,
    from,
    tokens = false,
    touch = false,
    name,
    hourly = false,
    month = 0,
  }: { daily: SpendChart; from: number; tokens?: boolean; touch?: boolean; name: (key: string) => string; hourly?: boolean; month?: number } = $props();
  const HOUR = 3_600_000;
  const n = $derived(daily.days - from);
  // Every slot: the days drawn, and in the month view the days still to come.
  const cols = $derived(Math.max(n, month));
  const val = (s: P.SpendSeries, i: number) => ((tokens ? s.tokens[from + i] : s.usd[from + i]) ?? 0);
  const totals = $derived(Array.from({ length: n }, (_, i) => daily.agents.reduce((t, s) => t + val(s, i), 0)));
  const top = $derived.by(() => {
    const m = Math.max(...totals, 0);
    if (m <= 0) return 1;
    if (tokens) {
      const p = 10 ** Math.floor(Math.log10(m));
      return Math.ceil(m / p) * p;
    }
    return Math.max(1, Math.ceil(m));
  });
  const fig = (x: number) => (tokens ? tok(x) : usd(x));
  // An unpriced slot in a partly priced range has usage even when its dollar bar is empty.
  const slotFigure = (i: number) => {
    if (!tokens && !totals[i]) {
      const count = daily.agents.reduce((n, s) => n + (s.tokens[from + i] ?? 0), 0);
      if (count) return WSP13.tokens(count) + ' · No reported cost';
    }
    return fig(totals[i]);
  };
  const axis = (x: number) => (tokens ? tok(x) : `$${Math.round(x * 100) / 100}`);
  const dayAt = (i: number) => {
    if (hourly) return daily.start + (from + i) * HOUR;
    const d = new Date(daily.start);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() + from + i).getTime();
  };
  let chosen = $state<number | null>(null);
  const at = $derived(Math.min(chosen ?? n - 1, n - 1));
  const line = $derived.by(() => {
    const parts = daily.agents
      .map((s) => [s.key === '*' ? WSP13.rest : name(s.key), val(s, at)] as [string, number])
      .filter(([, v]) => v > 0)
      .sort((a, b) => b[1] - a[1]);
    const today = at === n - 1;
    const replies = daily.replies[from + at] ?? 0;
    if (!replies && !totals[at]) return hourly ? WU24.nothingThatHour(dayAt(at), today) : WSP13.nothingThatDay(dayAt(at), today);
    return (hourly ? WU24.chosen : WSP13.chosen)(dayAt(at), today, slotFigure(at), replies, parts.slice(0, 2).map(([k, v]) => `${k} ${fig(v)}`), Math.max(0, parts.length - 2));
  });
  // A date every week, counted back from today so today's is last.
  // By the hour, one every six hours, none on the first two bars (its words would stand past the chart's left edge).
  const marks = $derived(Array.from({ length: n }, (_, i) => i).filter((i) => (n - 1 - i) % (hourly ? 6 : n > 40 ? 14 : 7) === 0 && (!hourly || i >= 2)));
  // The month view's marks: its first day at the left edge, today, and its last day at the right edge; an edge's mark
  // is left out where it would touch today's.
  const near = (a: number, b: number) => Math.abs(a - b) / Math.max(1, cols) < 0.14;
  const ends = $derived(
    month
      ? {
          first: !near(0, n - 1),
          last: cols > n && !near(cols - 1, n - 1),
          lastAt: (() => {
            const d = new Date(daily.start);
            return new Date(d.getFullYear(), d.getMonth(), d.getDate() + from + cols - 1).getTime();
          })(),
        }
      : null,
  );
  const label = (i: number) => (hourly ? WU24.hourLabel(dayAt(i)) : WSP13.dayLabel(dayAt(i)));
  const mark = (i: number) => (hourly ? WU24.hourMark(dayAt(i)) : WSP13.dayLabel(dayAt(i)));
  function key(e: KeyboardEvent) {
    let k = at;
    if (e.key === 'ArrowLeft') k = Math.max(0, at - 1);
    else if (e.key === 'ArrowRight') k = Math.min(n - 1, at + 1);
    else if (e.key === 'Home') k = 0;
    else if (e.key === 'End') k = n - 1;
    else return;
    e.preventDefault();
    chosen = k;
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('.dcb')[k]?.focus();
  }
</script>

<div class="dchart" class:touch class:wide={n > 40} class:hourly>
  <div class="dcplot" use:inspect={(index) => chosen = index} role="toolbar" aria-orientation="horizontal" aria-label={hourly ? WU24.byHour : WSP13.byDay} tabindex="-1" style:grid-template-columns="repeat({cols}, minmax(0, 1fr))" onkeydown={key}>
    <i class="dcg" style:bottom="50%" aria-hidden="true"><span class="num">{axis(top / 2)}</span></i>
    <i class="dcg" style:bottom="100%" aria-hidden="true"><span class="num">{axis(top)}</span></i>
    {#each totals as total, i (i)}
      <button class="dcb" class:on={i === at} class:dz={!total} tabindex={i === at ? 0 : -1} aria-label={i === at ? line : `${label(i)}: ${slotFigure(i)}`} onpointerenter={touch ? undefined : () => (chosen = i)} onclick={() => (chosen = i)}>
        {#if i === at && total}<span class="dctop num" class:start={i === 0} class:end={i === cols - 1} style:bottom="{(total / top) * 100}%">{fig(total)}</span>{/if}
        <span class="dcst" style:--day-delay="{Math.min(i * 36, 540)}ms" style:height="{(total / top) * 100}%">
          {#each daily.agents as s (s.key)}{#if val(s, i) > 0}<b style:background={agentColour(s.key)} style:flex-grow={val(s, i)}></b>{/if}{/each}
        </span>
      </button>
    {/each}
    {#each Array.from({ length: cols - n }) as _, i (i)}<i class="dcb dcfut" aria-hidden="true"></i>{/each}
  </div>
  <div class="dcx num" aria-hidden="true">
    {#if ends}
      {#if ends.first}<span class="dcx0">{mark(0)}</span>{/if}
      <span class="dcxt" class:st={(n - 0.5) / cols < 0.06} class:en={(n - 0.5) / cols > 0.94} style:left="{((n - 0.5) / cols) * 100}%">{WSP13.today}</span>
      {#if ends.last}<span class="dcx1">{WSP13.dayLabel(ends.lastAt)}</span>{/if}
    {:else}
      {#each marks as i (i)}<span style:left="{((i + 0.5) / n) * 100}%">{i === n - 1 ? (hourly ? WU24.now : WSP13.today) : mark(i)}</span>{/each}
    {/if}
  </div>
  <p class="dcline num" aria-live="polite">{line}</p>
</div>
