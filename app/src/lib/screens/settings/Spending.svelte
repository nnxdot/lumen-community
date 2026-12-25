<script lang="ts">
  // Settings, Spending: a pane of its own in round 23 (lumen-next-drawings/r23-settings/index.html "spending";
  // polish.html 13). The month in front: its total large, the forecast beside it and a line of the month so far; the
  // days by agent, each agent in its own colour (r24-usage: its logo's, --color-sp-*, lib/agent-colour.ts), for the month, the
  // last 7 days or today, with each agent's total under it; then the budgets that were in Notifications, each a bar
  // in the accent, amber past 80% and red at the limit, with Change (the editor is a dialog on a computer and a sheet
  // on a phone and the Fold). The figures are the engine's report (spend.get), so every device sees the same; the days
  // by agent are its `daily` (screens/spend/spend-pane.ts says what an older engine gets). Open Spending leads to the
  // whole page, as the old part did.
  // Round 28 (Sam's 115, "can we not make the budget options in Settings also open popups"): the budgets are set in
  // place here, no pop-up and no step to pick a project: the month's budget for all agents and every project as a row
  // with its own amount field, its spend this month and a bar (screens/spend/BudgetList.svelte). Saved as before.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  // r24-usage: each agent in its logo's colour, the same as This month's chart (lib/agent-colour.ts).
  import { agentColour } from '../../agent-colour';
  import BudgetList from '../spend/BudgetList.svelte';
  import { WSP, monthName, tok, usd } from '../spend/words-spend';
  import { WSP13 } from '../spend/words-spend-r13';
  import { allTokens, unitOf } from '../spend/unit.svelte';
  import { paneDays, sameDay, sparkline, type SpendRange } from '../spend/spend-pane';
  import { WRA } from './words-r23s-alerts';
  // Round 29 (Sam's 132): the switch for the agents' use outside Lumen.
  import { sumOf } from '../spend/where';
  import { WR29 } from '../spend/words-r29-spending';
  import '../spend/spend-pane.css';

  const app = useApp();
  const sp = app.spend;
  onMount(() => sp.watch());
  const r = $derived(sp.report);
  const touch = $derived(app.layout !== 'computer');
  const total = $derived(r ? sumOf(r, 'month') : null);
  const extra = $derived(r?.outside?.on ? r.outside.month.sum : undefined);
  const tokens = $derived(unitOf(r) === 'tokens');
  let range = $state<SpendRange>('month');
  const pd = $derived(r ? paneDays(r, range, tokens) : null);
  const spark = $derived(r ? sparkline(r, tokens) : '');
  const fig = (v: number) => (tokens ? WSP13.tokens(v) : usd(v));
  const short = (v: number) => (tokens ? tok(v) : usd(v));
  const name = (key: string) => (key === '*' ? WRA.rest : app.agentName(key));
  const colour = (key: string) => (key === '*' ? 'var(--color-spr)' : key === '' ? 'var(--color-acc)' : agentColour(key));
  const dayWord = (t: number) => (sameDay(t, app.minute) ? WRA.today : WSP13.dayLabel(t));
  // The month's whole length: the days still to come as empty slots after today, so a bar is a day's width.
  const slots = $derived.by(() => {
    if (!pd || !r) return 0;
    if (range !== 'month') return pd.days.length;
    const d = new Date(r.now);
    return Math.max(pd.days.length, new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate());
  });
  // The marks under the bars: the first day, about every week, and today.
  const marks = $derived.by(() => {
    const n = pd?.days.length ?? 0;
    return Array.from({ length: n }, (_, i) => i).filter((i) => i === n - 1 || (n - 1 - i) % 7 === 0);
  });
  function spending() {
    app.settingsTab = null;
    app.setNav('spend');
  }
  const RANGES: SpendRange[] = ['month', 'week', 'day'];
  const outside = $derived(r?.outside);
  const found = $derived((outside?.sources ?? []).map((s) => WR29.foundOne(app.agentName(s.agent), s.files)));
</script>

<div class="spp" class:touch>
  {#if !r || !total}
    <div class="card"><p class="fl sppw">{sp.failed ? WSP.failed : WSP.loading}</p></div>
  {:else}
    <div class="card spphero">
      <div class="spptop">
        <div class="sppbig"><b class="num">{tokens ? fig(allTokens(total)) : fig(total.usd)}</b><span>{WSP.thisMonth(r.now)}</span></div>
        <div class="sppfc">
          {#if !tokens && r.forecast && !extra?.replies}<b class="num">{usd(r.forecast.usd)}</b><span>{WRA.forecast}</span>{:else if !tokens && !extra?.replies}<span>{WRA.noForecast}</span>{/if}
        </div>
        {#if spark}
          <svg class="sppspark" viewBox="0 0 120 32" preserveAspectRatio="none" role="img" aria-label={WRA.spark(monthName(r.now))}><polyline points={spark} /></svg>
        {/if}
        <div class="seg3 sppseg" role="radiogroup" aria-label={WRA.range}>
          {#each RANGES as g (g)}
            <button class="k" class:on={range === g} role="radio" aria-checked={range === g} data-range={g} onclick={() => (range = g)}>{WRA.ranges[g]}</button>
          {/each}
        </div>
      </div>

      {#if pd && pd.top > 0}
        {#if range === 'day'}
          <div class="sppday" role="img" aria-label="{WRA.today}: {pd.totals.map((x) => `${name(x.key)} ${short(x.v)}`).join(', ') || fig(pd.top)}">
            {#each pd.days[0]?.parts ?? [] as x (x.key)}<i style:flex-grow={x.v} style:background={colour(x.key)}></i>{/each}
          </div>
        {:else}
          <div class="sppchart" role="img" aria-label={WRA.byDayLabel} style:grid-template-columns="repeat({slots}, minmax(0, 1fr))">
            {#each pd.days as d, i (i)}
              <span class="sppd" class:today={sameDay(d.t, app.minute)} title={WRA.dayBar(dayWord(d.t), short(d.total))}>
                <span class="sppst" style:height="{(d.total / pd.top) * 100}%">{#each d.parts as x (x.key)}<i style:flex-grow={x.v} style:background={colour(x.key)}></i>{/each}</span>
              </span>
            {/each}
            {#each Array.from({ length: slots - pd.days.length }) as _, i (i)}<span class="sppd to" aria-hidden="true"></span>{/each}
          </div>
          <div class="sppx num" aria-hidden="true">
            {#each marks as i (i)}{#if i === pd.days.length - 1}<span class:x1={slots === pd.days.length} class:x0={i / slots < 0.08} style:left={slots === pd.days.length ? undefined : i / slots < 0.08 ? '0' : `${((i + 0.5) / slots) * 100}%`}>{dayWord(pd.days[i].t)}</span>{:else if pd.days.length - 1 - i >= 4}<span class:x0={i / slots < 0.08} style:left={i / slots < 0.08 ? '0' : `${((i + 0.5) / slots) * 100}%`}>{dayWord(pd.days[i].t)}</span>{/if}{/each}
          </div>
        {/if}
      {:else}
        <p class="sppnone">{WRA.noneInRange[range]}</p>
      {/if}

      {#if pd?.totals.length}
        <div class="sppleg">
          {#each pd.totals as x (x.key)}<span><i style:background={colour(x.key)}></i><span class="ell">{name(x.key)}</span><b class="num">{short(x.v)}</b></span>{/each}
        </div>
      {:else if pd && !pd.split && pd.top > 0}
        <p class="sppnone">{WRA.noDaily}</p>
      {/if}
      <div class="sppopen">
        <button class="btn out sm k" onclick={spending}><Icon name="chart-no-axes-column" size={14} />{WRA.openSpending}</button>
      </div>
    </div>

    <h4 class="hd">{WRA.budgetsHead}</h4>
    <BudgetList report={r} {touch} />

    {#if outside}
      <h4 class="hd">{WR29.head}</h4>
      <div class="card spp29" data-outside-switch>
        <button class="fl sw k" role="switch" aria-checked={outside.on} onclick={() => void sp.setOutside(!outside.on)}>
          <span class="bx" class:on={outside.on}>{#if outside.on}<Icon name="check" size={10} />{/if}</span>
          <span class="swt"><b>{WR29.switchOn}</b><span>{WR29.switchText}</span></span>
        </button>
        {#if outside.on && (outside.readAt || !outside.reading)}
          <p class="fl note spp29n">{WR29.found(found)}</p>
        {:else if outside.on}
          <p class="fl note spp29n">{WR29.reading}</p>
        {/if}
      </div>
    {/if}
  {/if}
</div>
