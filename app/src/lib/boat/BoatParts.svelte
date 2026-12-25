<script lang="ts">
  // Round 26, lane boat: a line of parts ("4 vCPU · 8 GB · running 12m · $0.01 so far") that wraps only between its
  // parts, each dot staying at the end of its line, so no part is split ("so / far") and no line starts with a dot.
  let { line }: { line: string } = $props();
  const parts = $derived(line.split(' · ').filter(Boolean));
</script>

{#each parts as t, i (i)}<span class="bt-pt">{t}{#if i < parts.length - 1}{' ·'}{/if}</span>{#if i < parts.length - 1}{' '}{/if}{/each}
