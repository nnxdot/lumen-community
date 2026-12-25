<script lang="ts">
  // r11-more: the quiet two-way switch, $ or Tokens, as Usage's Left / Used (one soft box, the chosen half raised).
  // The arrow keys move between its halves.
  import type * as P from '../../protocol/types';
  import { WSP2 } from './words-spend-more';
  import { chooseUnit, unitOf, type SpendUnit } from './unit.svelte';

  let { report, touch = false }: { report: P.SpendReport | null; touch?: boolean } = $props();
  const unit = $derived(unitOf(report));
  function key(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    const next: SpendUnit = unit === 'usd' ? 'tokens' : 'usd';
    chooseUnit(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-u=${next}]`)?.focus();
  }
</script>

<div class="spunit" class:sptouch={touch} role="radiogroup" aria-label={WSP2.unit} tabindex="-1" onkeydown={key}>
  {#each [['usd', WSP2.dollars], ['tokens', WSP2.tokens]] as const as [u, label] (u)}
    <button class="k" data-u={u} class:on={unit === u} role="radio" aria-checked={unit === u} tabindex={unit === u ? 0 : -1} onclick={() => chooseUnit(u)}>{label}</button>
  {/each}
</div>
