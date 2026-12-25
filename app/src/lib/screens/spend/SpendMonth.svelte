<script lang="ts">
  // Round 13 (computer-spending.png and its one-day, empty, phone and Fold pictures): This month to read at a glance.
  // Round 26 (Sam's 28): the one Spending page.
  // Round 28 (Sam's 110, "it feels like a lot of shit at once"; her pick, way A of r28-notes/25-spending.html): a calm
  // page in one column. The range (the month so far, 24 hours, 30 or 90 days) over one headline for that range and
  // one chart of its days (the month's days still to come as empty slots), with its tokens in, out and from cache on
  // one line under it; then one "Where it went" card with an Agent / Model / Project switch, its top five and the rest
  // folded (WhereWent); then the limits, one row per agent (LimitsBlock); and at the foot one quiet line to Settings →
  // Spending, where the budgets are set (the budget card left the page). What the old page showed and where it went:
  // the four figures are the range's headline (each a press away), the forecast is in the month's headline, By
  // project's 30 days by project fold open under Where it went's projects for 30 days, the chosen day's line is the chart's.
  // Until three days have replies the 30 days are a strip with the days lit and today split by agent. With nothing
  // yet, zeros, one block saying what fills it, and the limits.
  // `part`: the whole page (`all`), or the Fold's left page (the range, headline, chart and tokens) and right page
  // (where it went, the limits and the line to Settings), so nothing sits across the crease.
  import type * as P from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { tok, usd } from './words-spend';
  import { WSP13 } from './words-spend-r13';
  import { WR28 } from './words-r28-spending';
  import { allTokens, rangeOf, unitOf } from './unit.svelte';
  import DayChart from './DayChart.svelte';
  import LimitsBlock from './LimitsBlock.svelte';
  import RangeSwitch from './RangeSwitch.svelte';
  import WhereWent from './WhereWent.svelte';
  import { chartOf, outsideOf } from './outside';
  import { WR29 } from './words-r29-spending';
  import { agentColour } from '../../agent-colour';
  import { WU24 } from './words-r24-usage';
  import { budgetBar } from './spend-pane';
  import { lumenSum, monthFrom, monthLength, sumOf } from './where';
  import './spend-r26.css';
  import './spend-r28.css';

  let { report: r, part = 'all', touch = false }: { report: P.SpendReport; part?: 'all' | 'left' | 'right'; touch?: boolean } = $props();
  const app = useApp();
  const inTokens = $derived(unitOf(r) === 'tokens');
  const daily = $derived(chartOf(r));
  const hourly = $derived(chartOf(r, true));
  const with90 = $derived(daily ? daily.replies.filter((x) => x > 0).length : r.days.filter((d) => d.replies > 0).length);
  const with30 = $derived(daily ? daily.replies.slice(-30).filter((x) => x > 0).length : with90);
  const range = $derived(rangeOf(r));
  const h24 = $derived(range === 1 && !!hourly);
  const own = $derived(lumenSum(r, range));
  const out = $derived(outsideOf(r, range)?.sum);
  const included = $derived(out && (out.replies || out.usd || allTokens(out)) ? out : undefined);
  const empty = $derived(!included && !with90 && !sumOf(r, 90).replies && !sumOf(r, 'month').replies);
  const todayOnly = $derived(!included && with90 === 1 && (daily?.replies.at(-1) ?? 0) > 0);
  const has = (p: 'left' | 'right') => part === 'all' || part === p;
  const name = (key: string) => app.agentName(key);
  // The headline: the range's sum, large, in dollars or tokens, and its replies (the month's with its forecast).
  const sum = $derived(sumOf(r, range));
  const tokAll = $derived(allTokens(sum));
  const noPrice = $derived(!inTokens && tokAll > 0 && !sum.usd && !sum.priced);
  const showTokens = $derived(inTokens || noPrice);
  const big = $derived(showTokens ? tok(tokAll) : usd(sum.usd));
  const period = $derived(WR28.period(range, r.now));
  const sub = $derived.by(() => {
    if (empty) return WSP13.noReplies;
    const parts = [WR28.repliesIn(sum.replies, period)];
    if (range === 'month' && !included && !showTokens && r.forecast) parts.push(WR28.onPace(r.forecast.usd));
    if (todayOnly) parts.push(WR28.firstDay);
    return parts.join(' · ');
  });
  const details = $derived.by(() => {
    const parts: string[] = [];
    if (out && range !== 'month' && !r.recent) parts.push(WR29.missing);

    if (noPrice) parts.push(WR29.onlyTokens);
    else if (!inTokens && (own.replies > own.priced || out?.unpriced || out?.worked)) parts.push(WR29.partial);
    if (r.outside?.on && !r.outside.readAt && r.outside.reading) parts.push(WR29.reading);
    return parts.join(' ');
  });
  // The tokens line: in, out and from cache, for the range.
  const cache = $derived(sum.cacheRead + sum.cacheWrite);
  const w = (v: number) => `${(v / Math.max(1, tokAll)) * 100}%`;
  // The chart: the month from its first day (the days to come as empty slots), or the last 30 or 90 days.
  const mFrom = $derived(monthFrom(r, daily));
  const from = $derived(!daily ? 0 : range === 'month' ? Math.max(0, mFrom) : Math.max(0, daily.days - (range === 1 ? 30 : range)));
  const legendOf = (agents: P.SpendSeries[], f: number) => agents.filter((s) => (showTokens ? s.tokens : s.usd).slice(f).some((x) => x > 0));
  const legend = $derived(h24 && hourly ? legendOf(hourly.agents, 0) : daily ? legendOf(daily.agents, from) : []);
  // The strip of the last 30 days, and today by agent, until three days have replies.
  const strip = $derived.by(() => {
    if (!daily) return [];
    const d0 = new Date(daily.start);
    return daily.replies.slice(-30).map((n, i) => {
      const t = new Date(d0.getFullYear(), d0.getMonth(), d0.getDate() + daily.days - 30 + i).getTime();
      return { n, t, wk: [0, 6].includes(new Date(t).getDay()) };
    });
  });
  const one = (x: number) => (showTokens ? tok(x) : usd(x));
  const todayParts = $derived.by(() => {
    if (!daily) return [];
    const v = (s: P.SpendSeries) => (showTokens ? s.tokens.at(-1) : s.usd.at(-1)) ?? 0;
    const all = daily.agents.map((s) => ({ key: s.key, v: v(s) })).filter((x) => x.v > 0);
    const total = all.reduce((t, x) => t + x.v, 0) || 1;
    return all.map((x) => ({ ...x, pct: (x.v / total) * 100 }));
  });
  // The line to Settings, with the month's budget for all agents where one is set.
  const all = $derived(r.budgets.find((b) => !b.projectId));
  const bar = $derived(all ? budgetBar(all) : null);
  const budgetLine = $derived(
    !bar ? '' : bar.tone === 'over' ? WR28.budgetReached : bar.tone === 'warn' ? WR28.budgetPast : WR28.budgetNow(bar.tokens ? tok(bar.used) : usd(bar.used), bar.tokens ? `${tok(bar.of)} ${WR28.tokensWord}` : usd(bar.of)),
  );
</script>

{#snippet head()}
  <div class="s28range"><RangeSwitch report={r} {touch} /></div>
  <div class="s28hero">
    <div class="s28big num" class:z0={empty}>{big}{#if showTokens}<span>{WR28.tokensWord}</span>{/if}</div>
    <div class="s28sub">{sub}</div>
    {#if details}<div class="s28sub">{details}</div>{/if}
  </div>
{/snippet}

{#snippet chart()}
  {#if (h24 && hourly) || (daily && (with30 >= 3 || included))}
    <section class="s28chart" aria-label={h24 ? WU24.byHour : WSP13.byDay}>
      {#if legend.length > 1}
        <div class="s28leg">{#each legend as s (s.key)}<span><i style:background={agentColour(s.key)}></i>{s.key === '*' ? WSP13.rest : name(s.key)}</span>{/each}</div>
      {/if}
      {#key range}
        {#if h24 && hourly}
          <DayChart daily={hourly} from={0} hourly tokens={showTokens} {touch} {name} />
        {:else if daily && range === 'month' && mFrom >= 0}
          <DayChart {daily} {from} month={monthLength(r.now)} tokens={showTokens} {touch} {name} />
        {:else if daily}
          <DayChart {daily} {from} tokens={showTokens} {touch} {name} />
        {/if}
      {/key}
    </section>
  {:else if daily}
    <section class="smfirst s28chart" aria-label={WSP13.last30}>
      <div class="smh"><h3>{WSP13.last30}</h3><span class="rt">{WSP13.daysWith(with30)}</span></div>
      <div class="smstrip" aria-hidden="true">{#each strip as s, i (i)}<i class:on={s.n > 0} class:today={i === strip.length - 1} class:wk={s.wk}></i>{/each}</div>
      <div class="smstx"><span>{WSP13.dayLabel(strip[0]?.t ?? r.now)}</span><b>{WSP13.today}</b></div>
      {#if todayParts.length}
        <h3 class="smh2">{WSP13.todayByAgent}</h3>
        <div class="smsplit">{#each todayParts as x, i (x.key)}<i style:background={agentColour(x.key)} style:width="{x.pct}%">{i === 0 ? `${x.key === '*' ? WSP13.rest : name(x.key)} · ${one(x.v)}` : one(x.v)}</i>{/each}</div>
      {/if}
      <p class="note">{WSP13.chartLater}</p>
    </section>
  {/if}
  {#if tokAll > 0}
    <div class="s28tl num" role="group" aria-label="{WR28.tokensLine}: {WSP13.in} {tok(sum.input)}, {WSP13.out} {tok(sum.output)}, {WSP13.cache} {tok(cache)}">
      <span class="s28tlb" aria-hidden="true"><i class="ti" style:width={w(sum.input)}></i><i class="to" style:width={w(sum.output)}></i><i class="tc" style:width={w(cache)}></i></span>
      <span aria-hidden="true"><i class="k ti"></i>{WSP13.in}<b>{tok(sum.input)}</b></span>
      <span aria-hidden="true"><i class="k to"></i>{WSP13.out}<b>{tok(sum.output)}</b></span>
      <span aria-hidden="true"><i class="k tc"></i>{WSP13.cache}<b>{tok(cache)}</b></span>
    </div>
  {/if}
{/snippet}

{#snippet nothing(cta: boolean)}
  <div class="smempty s28none">
    <span class="ei"><Icon name="chart-no-axes-column" size={18} /></span><b>{WSP13.nothing(r.now)}</b><span>{WSP13.nothingSub}</span>
    {#if cta}<button class="btn pri sm k" onclick={() => app.startNew()}><Icon name="plus" size={14} />{WSP13.newThread}</button>{/if}
  </div>
{/snippet}

{#snippet rest()}
  {#if empty}{@render nothing(!touch)}{:else}
    <WhereWent report={r} {range} tokens={showTokens} {touch} />
  {/if}
  <LimitsBlock {touch} />
  <button class="s28ql k" onclick={() => app.openSettings('spending')}>
    <Icon name="settings" size={14} />
    <span>{#if budgetLine}<b class="t-{bar?.tone}">{budgetLine}</b>{' '}{/if}{WR28.budgetsIn}</span>
    <Icon name="chevron-right" size={12} />
  </button>
{/snippet}

<div class="smo s28" class:touch data-part={part}>
  {#if has('left')}
    {@render head()}
    {#if !empty}{@render chart()}{/if}
  {/if}
  {#if has('right')}{@render rest()}{/if}
</div>
