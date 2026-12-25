<script lang="ts">
  // Round 10 (lane r10-list; locked-2026-11-26/usage-open.png): the usage card, opened from the foot's usage marks as
  // a pop-up over them. The card is the one the sidebar had (screens/UsageCard.svelte): pressed, or its "left" key,
  // it opens the full usage view, which then takes this pop-up's place. Loaded when first opened.
  import Pop from './Pop.svelte';
  import UsageCard from '../screens/UsageCard.svelte';
  import { usagePop } from '../state/usage.svelte';
  import { WPL } from './words-places';

  let { anchor, onClose }: { anchor: HTMLElement; onClose: () => void } = $props();
  $effect(() => {
    if (usagePop.open) onClose();
  });
</script>

<Pop {anchor} label={WPL.usage} place="above" align="start" width={228} {onClose} cls="pl-usepop">
  <UsageCard />
</Pop>
