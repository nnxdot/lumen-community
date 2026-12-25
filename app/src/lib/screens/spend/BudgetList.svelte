<script lang="ts">
  // Round 28, lane spending (Sam's 115; her picture her/115-budget-which-project.png, "Budget for which project?", a
  // bare sheet): the budgets set in place in Settings → Spending, no pop-up and no step to pick a project. The month's
  // budget for all agents first, then "A budget for each project": every project as a row of its own (BudgetRow), with
  // its spend this month, a bar and its own amount field; those with a budget first, then by what they spent, then by
  // name. Past eight, the rest fold under "Show N more projects". A budget kept for a project that was removed still
  // shows, so it can be taken off. One switch says whether the fields are in dollars or in tokens; a budget kept in
  // the other unit says so in its field. Replaces the old Budgets list and its editor (BudgetEdit) here.
  import type * as P from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import BudgetRow from './BudgetRow.svelte';
  import { WSP } from './words-spend';
  import { WR28 } from './words-r28-spending';
  import { allTokens, unitOf, type SpendUnit } from './unit.svelte';
  import './spend-r28-budgets.css';

  let { report: r, touch = false }: { report: P.SpendReport; touch?: boolean } = $props();
  const app = useApp();
  const FIRST = 8;
  // The fields' unit: the all-agents budget's, else most budgets', else what the Spending page shows.
  function startUnit(): SpendUnit {
    const all = r.budgets.find((b) => !b.projectId);
    if (all) return all.unit === 'tokens' ? 'tokens' : 'usd';
    if (r.budgets.length) return r.budgets.filter((b) => b.unit === 'tokens').length * 2 > r.budgets.length ? 'tokens' : 'usd';
    return unitOf(r);
  }
  // svelte-ignore state_referenced_locally
  let unit = $state<SpendUnit>(startUnit());
  const all = $derived(r.budgets.find((b) => !b.projectId));
  const spendOf = (id: string) => r.projects.find((x) => x.key === id);
  const v = (s: P.SpendSum | undefined) => (!s ? 0 : unit === 'tokens' ? allTokens(s) : s.usd || 0);
  const rows = $derived.by(() => {
    const ids = new Set(app.projects.map((p) => p.id));
    const list = [
      ...app.projects.map((p) => ({ id: p.id, project: p as P.Project | undefined, name: p.name })),
      // A budget for a project that is gone: kept, so it can be taken off.
      ...r.budgets.filter((b) => b.projectId && !ids.has(b.projectId)).map((b) => ({ id: b.projectId!, project: undefined, name: WSP.goneProject })),
    ].map((x) => ({ ...x, budget: r.budgets.find((b) => b.projectId === x.id), spend: spendOf(x.id) }));
    const big = Math.max(1e-9, ...list.map((x) => v(x.spend)));
    return list
      .map((x) => ({ ...x, share: v(x.spend) / big }))
      .sort((a, b) => Number(!!b.budget) - Number(!!a.budget) || v(b.spend) - v(a.spend) || a.name.localeCompare(b.name));
  });
  // Past eight, the rest fold; a row with a budget is always shown.
  const cut = $derived(Math.max(FIRST, rows.filter((x) => x.budget).length));
  let more = $state(false);
  const shown = $derived(more || rows.length <= cut + 1 ? rows : rows.slice(0, cut));
  function key(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    unit = unit === 'usd' ? 'tokens' : 'usd';
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-u=${unit}]`)?.focus();
  }
</script>

<div class="card s28bl" class:touch>
  <div class="s28blh">
    <p>{WR28.budgetsHelp}</p>
    <div class="seg3 s28blu" role="radiogroup" aria-label={WR28.inWhat} tabindex="-1" onkeydown={key}>
      {#each [['usd', WR28.dollars], ['tokens', WR28.tokens]] as const as [u, label] (u)}
        <button type="button" class="k" data-u={u} class:on={unit === u} role="radio" aria-checked={unit === u} tabindex={unit === u ? 0 : -1} onclick={() => (unit = u)}>{label}</button>
      {/each}
    </div>
  </div>
  <BudgetRow name={WR28.allAgents} budget={all} spentUsd={r.month.usd} spentTokens={allTokens(r.month)} {unit} {touch} />
  <h5 class="s28blsub">{WR28.eachProject}</h5>
  {#if rows.length}
    {#each shown as x (x.id)}
      <BudgetRow projectId={x.id} project={x.project} name={x.name} budget={x.budget} spentUsd={x.spend?.usd ?? 0} spentTokens={x.spend ? allTokens(x.spend) : 0} share={x.share} {unit} {touch} />
    {/each}
    {#if rows.length > cut + 1}
      <button type="button" class="s28blmore k" aria-expanded={more} onclick={() => (more = !more)}>
        <span>{more ? WR28.fewerProjects : WR28.moreProjects(rows.length - cut)}</span><Icon name={more ? 'chevron-up' : 'chevron-down'} size={13} />
      </button>
    {/if}
  {:else}
    <p class="s28blnone">{WR28.noProjects}</p>
  {/if}
</div>
