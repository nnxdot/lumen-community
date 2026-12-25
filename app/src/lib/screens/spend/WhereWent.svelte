<script lang="ts">
  // Round 28 (Sam's 110, way A of r28-notes/25-spending.html; "the By Project and by Agent could go on forever"): one
  // card instead of three lists, with a switch for Agent, Model or Project. Each shows its top five as ranked rows
  // (mark, name, bar, figure, share), and the rest fold into "Show 9 more" as plain short lines. In dollars, rows whose
  // agents said tokens and no money come last, in tokens, with no bar. Each list follows the page's range where the
  // report has the figures for it (where.ts), and its head says the period when it covers another one. A row's tip
  // has its replies and its tokens in, out and from cache, as the old lists' rows had. By project's 30 days by project
  // (the old list's graph) fold open under the projects when the page shows 30 days.
  import type * as P from '../../protocol/types';
  import { useApp } from '../../state/context';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import Icon from '../../ui/Icon.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import { agentColour } from '../../agent-colour';
  import { modelName as shownName, tidyId } from '../../model-name';
  import { WSP, tok, usd } from './words-spend';
  import { WSP2 } from './words-spend-more';
  import { WR29 } from './words-r29-spending';
  import { WR28 } from './words-r28-spending';
  import { WSP12 } from './words-spend-r12';
  import TrendBars from './TrendBars.svelte';
  import { whereList, type PageRange, type WhereBy, type WhereRow } from './where';

  let { report: r, range, tokens, touch = false }: { report: P.SpendReport; range: PageRange; tokens: boolean; touch?: boolean } = $props();
  const app = useApp();
  const KEY = 'lumen.spend.where';
  function read(): WhereBy {
    try {
      const v = localStorage.getItem(KEY);
      return v === 'model' || v === 'project' ? v : 'agent';
    } catch {
      return 'agent';
    }
  }
  let by = $state<WhereBy>(read());
  let open = $state(false);
  function pick(v: WhereBy) {
    if (v === by) return;
    by = v;
    open = false;
    try {
      localStorage.setItem(KEY, v);
    } catch {
      /* kept for this visit only */
    }
  }
  const BYS: [WhereBy, string][] = [
    ['agent', WR28.agent],
    ['model', WR28.model],
    ['project', WR28.project],
  ];
  function key(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    const i = BYS.findIndex(([v]) => v === by);
    const next = BYS[(i + (e.key === 'ArrowRight' ? 1 : BYS.length - 1)) % BYS.length][0];
    pick(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-by="${next}"]`)?.focus();
  }
  const list = $derived(whereList(r, by, range, tokens));
  const projectOf = (k: string) => app.projects.find((p) => p.id === k);
  function modelName(id: string): string {
    if (!id) return WSP.noModel;
    for (const a of app.agents) {
      const m = a.models.find((x) => x.id === id);
      if (m) return shownName(m);
    }
    return tidyId(id);
  }
  function nameOf(x: WhereRow): string {
    if (x.lumenSubtotal) return by === 'model' ? WR29.subtotal : WR28.allAgents;
    if (by === 'agent') return x.key === '*' ? WR28.otherAgents : app.agentName(x.key);
    if (by === 'model') return modelName(x.key);
    if (x.key === '*') return WR28.otherProjects;
    return x.key ? (projectOf(x.key)?.name ?? WSP.goneProject) : WSP.noProject;
  }
  // A tokens-only row in dollars: its tokens as the figure, "tokens only" where its bar would be, no share.
  const value = (x: WhereRow) => (tokens || x.quiet ? tok(x.tokens) : usd(x.usd));
  const share = (x: WhereRow) => (x.quiet ? '' : x.tiny ? WR28.under1 : `${x.pct}%`);
  const tip = (x: WhereRow) => [
    nameOf(x),
    WR29.counts(x.replies ?? 0, x.messages ?? 0),
    x.sum ? WSP2.inOut(x.sum.input, x.sum.output, x.sum.cacheRead + x.sum.cacheWrite) : '',
    !tokens && x.partial ? WR29.partial : '',
  ].filter(Boolean).join(' · ');
  const together = $derived(tokens || list.moreUsd <= 0 ? `${tok(list.moreTokens)} ${WR28.tokensWord}` : usd(list.moreUsd));
  const note = $derived(list.period !== range ? WR28.periodShort(list.period, r.now) : '');
  const empty = $derived(!list.top.length);
  const trend = $derived(by === 'project' && range === 30 && r.trend && r.trend.projects.length > 1 ? r.trend : null);
  let trendOpen = $state(false);
</script>

{#snippet mark(x: WhereRow)}
  {#if x.lumenSubtotal}
    <Icon name="zap" size={14} />
  {:else if by === 'agent'}
    {#if x.key === '*'}<i class="s28dot rest"></i>{:else}<AgentIcon agentId={x.key} size={15} />{/if}
  {:else if by === 'model'}
    <Icon name="zap" size={14} />
  {:else if x.key === '*'}
    <i class="s28dot rest"></i>
  {:else}
    <ProjectIcon project={projectOf(x.key)} size={16} />
  {/if}
{/snippet}

<section class="s28card s28where" class:touch aria-label={WR28.where}>
  <div class="s28h">
    <h3>{WR28.where}</h3>
    {#if note}<span class="s28note ell">{note}</span>{/if}
    <div class="spunit s28by" class:sptouch={touch} role="radiogroup" aria-label={WR28.by} tabindex="-1" onkeydown={key}>
      {#each BYS as [v, label] (v)}
        <button class="k" data-by={v} class:on={by === v} role="radio" aria-checked={by === v} tabindex={by === v ? 0 : -1} onclick={() => pick(v)}>{label}</button>
      {/each}
    </div>
  </div>
  {#if by === 'model' && list.period !== 'month' && list.top.concat(list.more).some((x) => x.lumenSubtotal)}
    <p class="s28sub">{WR29.grouped}</p>
  {/if}
  {#if empty}
    <p class="s28empty">{WR28.nothingHere(WR28.period(list.period, r.now))}</p>
  {:else}
    {#each list.top as x (x.lumenSubtotal ? null : x.key)}
      <div class="s28br" class:quiet={x.quiet} title={tip(x)}>
        <span class="s28bi">{@render mark(x)}</span>
        <span class="s28bn ell bidi">{nameOf(x)}</span>
        <span class="s28bm" class:q={x.quiet} aria-hidden={x.quiet ? undefined : 'true'}>{#if x.quiet}{WR28.tokensOnly}{:else}<b class={by === 'agent' ? '' : 'ink'} style:background={by === 'agent' && x.key !== '*' ? agentColour(x.key) : undefined} style:transform="scaleX({Math.max(0.01, x.share)})"></b>{/if}</span>
        <span class="s28bv num">{value(x)}</span>
        <span class="s28bp num">{share(x)}</span>
      </div>
    {/each}
    {#if list.more.length}
      {#if open}
        <div class="s28more">
          {#each list.more as x (x.lumenSubtotal ? null : x.key)}
            <div class="s28tr" class:quiet={x.quiet} title={tip(x)}>
              <span class="s28bi">{@render mark(x)}</span>
              <span class="s28bn ell bidi">{nameOf(x)}</span>
              <span class="s28bv num">{value(x)}</span>
              <span class="s28bp num">{x.quiet ? WR28.tokensOnly : share(x)}</span>
            </div>
          {/each}
        </div>
      {/if}
      <button class="s28mr k" aria-expanded={open} onclick={() => (open = !open)}>
        <span>{open ? WR28.showFewer : WR28.showMore(list.more.length)}</span>
        {#if !open}<span class="s28m2 num">{WR28.together(together)}</span>{/if}
        <Icon name={open ? 'chevron-up' : 'chevron-down'} size={13} />
      </button>
    {/if}
  {/if}
  {#if trend}
    <button class="s28mr s28tk k" aria-expanded={trendOpen} onclick={() => (trendOpen = !trendOpen)}>
      <span>{WSP12.trend(WSP.byProject)}</span><Icon name={trendOpen ? 'chevron-up' : 'chevron-down'} size={13} />
    </button>
    {#if trendOpen}
      <div class="s28trend">
        <TrendBars {trend} series={trend.projects} name={(k) => (k === '*' ? WR28.otherProjects : k ? (projectOf(k)?.name ?? WSP.goneProject) : WSP.noProject)} {tokens} {touch} label={WSP12.trend(WSP.byProject)} />
      </div>
    {/if}
  {/if}
</section>
