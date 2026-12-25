<script lang="ts">
  // The Spending page's body (SHELL-02, AGENTS-13; PROTOCOL-2.md "Spend and budgets"): this month as the engine counts
  // it, so every device sees one set of figures. Dollars are what the agents said; an agent that says tokens and no
  // money is counted in tokens (UnitSwitch, a preference of this device).
  // Round 26 (Sam's 28): one page, the This month one (SpendMonth), with what the other four pages had in it: By
  // project and By agent (with By model) as its columns, Limits as its third, the budgets from the month's budget card.
  // On a computer and a phone the whole page (`part` all); on the Fold the figures, the budget and the limits on the
  // left page (`part` summary) and the rest on the right (`part` detail).
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { WSP } from './words-spend';
  import SpendMonth from './SpendMonth.svelte';

  let { part = 'all', touch = false }: { part?: 'all' | 'summary' | 'detail'; touch?: boolean } = $props();
  const app = useApp();
  const sp = app.spend;
  onMount(() => sp.watch());
  const r = $derived(sp.report);
</script>

<div class="spg" class:sptouch={touch} data-part={part}>
  {#if r}
    <SpendMonth report={r} part={part === 'summary' ? 'left' : part === 'detail' ? 'right' : 'all'} {touch} />
  {:else if sp.failed}
    <div class="spnone"><Icon name="circle-alert" size={20} /><span>{WSP.failed}</span><button class="btn out sm k" onclick={() => void sp.load()}>{WSP.tryAgain}</button></div>
  {:else}
    <p class="spload" aria-live="polite">{WSP.loading}</p>
  {/if}
</div>
