<script lang="ts">
  // A change's size as five 6 px squares split green and red in its proportion (POLISH.md 1 and 14): radius 1.5,
  // 1.5 px apart. Hidden from a screen reader: the +add and −del beside it say it.
  import { diffSquares } from '../words';

  let { add, del }: { add: number; del: number } = $props();
  const g = $derived(diffSquares(add, del));
</script>

{#if add + del > 0}
  <span class="dsq" aria-hidden="true">{#each [0, 1, 2, 3, 4] as i (i)}<i class:r={i >= g}></i>{/each}</span>
{/if}
