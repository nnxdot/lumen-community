<script lang="ts">
  // Round 26 (Sam's 28, drawing r26-notes/4-spending.html): the range of the one Spending page: 24 hours (where the
  // engine sends the hours), 30 days, 90 days. It changes the whole page. The arrow keys move between its parts.
  // Round 28 (Sam's 110, way A of r28-notes/25-spending.html): the month so far first ("December so far"), and the
  // switch sits on the page over the one headline and chart it drives, not in the bar.
  import type * as P from '../../protocol/types';
  import { WR26 } from '../../words-r26-usage';
  import { WR28 } from './words-r28-spending';
  import { rangeOf, spendView, type SpendRange } from './unit.svelte';

  let { report, touch = false }: { report: P.SpendReport | null; touch?: boolean } = $props();
  const ranges = $derived<SpendRange[]>(report?.hourly ? ['month', 1, 30, 90] : ['month', 30, 90]);
  const range = $derived(rangeOf(report));
  const label = (g: SpendRange) => (g === 'month' ? WR28.monthSoFar(report?.now ?? Date.now()) : WR28.ranges[g]);
  function key(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    const i = ranges.indexOf(range);
    const next = ranges[(i + (e.key === 'ArrowRight' ? 1 : ranges.length - 1)) % ranges.length];
    spendView.range = next;
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-range="${next}"]`)?.focus();
  }
</script>

<div class="spunit sprange" class:sptouch={touch} role="radiogroup" aria-label={WR26.range} tabindex="-1" onkeydown={key}>
  {#each ranges as g (g)}
    <button class="k" data-range={g} class:on={range === g} role="radio" aria-checked={range === g} tabindex={range === g ? 0 : -1} onclick={() => (spendView.range = g)}>{label(g)}</button>
  {/each}
</div>
