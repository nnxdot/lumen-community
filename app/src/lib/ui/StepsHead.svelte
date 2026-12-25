<script lang="ts">
  // The heading over a list of steps with their totals at its right (POLISH.md 46): "What Codex did before asking",
  // then "3 steps · 3.3s · +46 −9", from the parts that exist.
  import type { Step } from '../protocol/types';
  import { duration } from '../time';
  import { n0, stepTotals } from '../words';

  let { text, steps }: { text: string; steps: readonly Step[] } = $props();
  const t = $derived(stepTotals(steps));
</script>

<h4 class="hd hs">
  <span class="ell">{text}</span>
  {#if t}
    <span class="hsum">{t.count}{#if t.ms !== undefined}{' · '}{duration(t.ms)}{/if}{#if t.add || t.del}{' · '}{#if t.add}<span class="ad">+{n0(t.add)}</span>{/if}{#if t.add && t.del}{' '}{/if}{#if t.del}<span class="rm">−{n0(t.del)}</span>{/if}{/if}</span>
  {/if}
</h4>
