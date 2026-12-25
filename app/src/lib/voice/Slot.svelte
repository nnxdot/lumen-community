<script lang="ts">
  // Where a piece of voice shows inside another lane's screen: one line there, the part loaded when first needed.
  import { parts, type Part } from './slots.svelte';
  let { part, ...rest }: { part: Part; [k: string]: unknown } = $props();
  $effect(() => {
    void parts.get(part);
  });
  const C = $derived(parts.c[part]);
</script>

{#if C}<C {...rest} />{/if}
