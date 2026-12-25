<script lang="ts">
  // Spending on a phone (one page, Back to Machines) and on the open Fold (`side`: the month's figures, the budget and
  // the limits on the left page, by day and the breakdowns on the right, so nothing sits across the crease). The
  // budget's editor is a sheet.
  // Round 26 (Sam's 28): the one Spending page in one scroll, in the computer's order; the range (24 hours, 30 or 90
  // days) under the head, over the page it changes (on the Fold, over the right page, where the chart is).
  // Round 28 (Sam's 110, way A): the range is the page's own, over its headline (on the Fold the left page, with the
  // chart); the budgets are set in Settings → Spending (Sam's 115), so there is no budget sheet here any more.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { WSP } from './words-spend';
  import Spending from './Spending.svelte';
  // Round 13: the $ / Tokens switch in the head, beside the title, as the redrawn page has it.
  import UnitSwitch from './UnitSwitch.svelte';
  import './spend-r26.css';

  let { side }: { side?: 'left' | 'right' } = $props();
  const app = useApp();
  const fold = $derived(!!side);
</script>

<div class="psp" class:fold data-side={side}>
  {#if side !== 'right'}
    <div class="psptop">
      <button class="rb k" aria-label={WSP.back} onclick={() => app.setNav('machines')}><Icon name="chevron-left" size={19} /></button>
      <h1 class="ell">{WSP.title}</h1>
      <UnitSwitch report={app.spend.report} touch />
    </div>
  {/if}
  <div class="pspbody">
    <Spending part={side === 'left' ? 'summary' : side === 'right' ? 'detail' : 'all'} touch />
  </div>
</div>
