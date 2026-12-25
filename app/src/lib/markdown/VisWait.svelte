<script lang="ts">
  // Round 18 (lane open): where a visual will be while its renderer loads: a quiet block of the size it had when last
  // drawn (parts.svelte.ts keeps it per block, across a restart too), else a likely size for its kind. Never its source.
  import { guess, sizeOf } from './parts.svelte';
  let { k, lang, v, layout }: { k: string; lang: string; v: string; layout: string } = $props();
  const z = $derived(sizeOf(k) ?? [guess(lang, v, layout), lang === 'math' ? 6 : 10, lang === 'math' ? 10 : 16]);
</script>

<div class="vis-wait" class:vis-math={lang === 'math'} aria-hidden="true" style:height="{z[0]}px" style:margin-top="{z[1]}px" style:margin-bottom="{z[2]}px"></div>
