<script lang="ts">
  import { inspect } from './inspect';
  // r12-settings: the last 30 days above By project or By agent: one bar a day, stacked by the biggest six (each in its
  // own colour, the one its row in the list below carries), the rest together in grey; in dollars or tokens by the
  // page's switch (tokens where no day said money). A line under it says the chosen day (today at first), the biggest
  // three of it by name: a pointer over a bar, a tap or the arrow keys choose another. Nothing moves by itself.
  import type * as P from '../../protocol/types';
  import { WSP, tok, usd } from './words-spend';
  import { WSP12 } from './words-spend-r12';
  import './trend.css';

  // r24-usage: `colour`, a series' own colour (an agent's, lib/agent-colour.ts) in place of the six by rank.
  let { trend, series, name, tokens = false, touch = false, label, colour }: { trend: P.SpendTrend; series: P.SpendSeries[]; name: (key: string) => string; tokens?: boolean; touch?: boolean; label: string; colour?: (key: string) => string } = $props();
  const money = $derived(!tokens && series.some((s) => s.usd.some((x) => x > 0)));
  const val = (s: P.SpendSeries, i: number) => (money ? s.usd[i] : s.tokens[i]) ?? 0;
  const n = $derived(trend.days);
  const totals = $derived(Array.from({ length: n }, (_, i) => series.reduce((t, s) => t + val(s, i), 0)));
  const top = $derived(Math.max(1e-9, ...totals));
  const dayAt = (i: number) => {
    const d = new Date(trend.start);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() + i).getTime();
  };
  let chosen = $state<number | null>(null);
  const at = $derived(chosen ?? n - 1);
  const parts = (i: number): [string, number][] =>
    series
      .map((s) => [s.key === '*' ? WSP12.rest : name(s.key), val(s, i)] as [string, number])
      .filter(([, v]) => v > 0)
      .sort((a, b) => b[1] - a[1]);
  const lineOf = (i: number) => {
    const p = parts(i);
    const shown = WSP12.dayLine(dayAt(i), p.slice(0, 3), money);
    return p.length > 3 ? `${shown} ${WSP12.more(p.length - 3)}` : shown;
  };
  const line = $derived(lineOf(at));
  // The marks under the chart: a date every week, counted back from today so today's is last.
  const marks = $derived(Array.from({ length: n }, (_, i) => i).filter((i) => (n - 1 - i) % 7 === 0));
  function key(e: KeyboardEvent) {
    let k = at;
    if (e.key === 'ArrowLeft') k = Math.max(0, at - 1);
    else if (e.key === 'ArrowRight') k = Math.min(n - 1, at + 1);
    else if (e.key === 'Home') k = 0;
    else if (e.key === 'End') k = n - 1;
    else return;
    e.preventDefault();
    chosen = k;
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>('.trb')[k]?.focus();
  }
</script>

<div class="trend" class:sptouch={touch}>
  <div class="trtop num" aria-hidden="true">{money ? usd(top) : tok(top)}</div>
  <div class="trplot" use:inspect={(index) => chosen = index} role="toolbar" aria-orientation="horizontal" aria-label={label} tabindex="-1" style:grid-template-columns="repeat({n}, minmax(0, 1fr))" onkeydown={key}>
    {#each totals as t, i (i)}
      <button class="trb" class:on={i === at} tabindex={i === at ? 0 : -1} aria-label={lineOf(i)} onpointerenter={touch ? undefined : () => (chosen = i)} onclick={() => (chosen = i)}>
        <span class="trst" style:height="{t > 0 ? Math.max(2, (t / top) * 100) : 0}%">
          {#each series as s, j (s.key)}
            {@const v = val(s, i)}
            {#if v > 0}<b class="trs {colour ? '' : `spc${s.key === '*' ? 'r' : j}`}" style:background={colour?.(s.key)} style:flex-grow={v}></b>{/if}
          {/each}
        </span>
      </button>
    {/each}
  </div>
  <div class="trx num" aria-hidden="true">
    {#each marks as i (i)}<span style:left="{((i + 0.5) / n) * 100}%">{WSP.dayShort(dayAt(i))}</span>{/each}
  </div>
  <p class="trline num" aria-live="polite">{line}</p>
</div>
