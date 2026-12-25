<script lang="ts">
  // A code block's text in colour (POLISH.md 3): what one line leaves open (a block comment, a long string) carried to
  // the next. A fence with no language is drawn plain. While a reply streams only its open last block is read again.
  import { syn } from './syn.svelte';

  let { text, lang }: { text: string; lang?: string | null } = $props();
  $effect(() => {
    if (lang && !syn.h) void syn.load();
  });
  const lines = $derived.by(() => {
    const h = syn.h;
    if (!lang || !h) return null;
    const l = h.langOf(lang);
    return l ? h.blockTokens(text, l) : null;
  });
</script>

{#if lines}{#each lines as l, i (i)}{#if i}{'\n'}{/if}{#each l as t, j (j)}{#if t.k}<span class="sy-{t.k}">{t.v}</span>{:else}{t.v}{/if}{/each}{/each}{:else}{text}{/if}
