<script lang="ts">
  // One line of code in colour (POLISH.md 3), for a windowed diff: only the lines drawn are read, each once.
  // `lang` is a file's path or a fence's word ("ts", "rust"); with none, or one the highlighter doesn't know, the line
  // is plain. Put it inside the line's <code>: `<code><CodeLine text={l.text} lang={file.path} /></code>`.
  // `parts` are the line cut into pieces whose joined text is `text`, those with `m` marked as the words that changed
  // (31): each is drawn as <mark class="wd"> with the code's colours inside it.
  import { syn } from './syn.svelte';
  import type { Tok } from './highlight';
  import { splitTokens } from './split';

  let { text, lang, parts }: { text: string; lang?: string | null; parts?: readonly { t: string; m?: boolean }[] } = $props();
  $effect(() => {
    if (lang && !syn.h) void syn.load();
  });
  const toks = $derived(lang && syn.h ? syn.h.lineTokens(text, syn.h.langOf(lang)) : null);
  const cut = $derived(parts ? splitTokens(toks ?? [{ k: '', v: text }], parts) : null);
</script>

{#snippet run(ts: readonly Tok[])}{#each ts as t, i (i)}{#if t.k}<span class="sy-{t.k}">{t.v}</span>{:else}{t.v}{/if}{/each}{/snippet}
{#if cut}{#each cut as c, i (i)}{#if c.m}<mark class="wd">{@render run(c.toks)}</mark>{:else}{@render run(c.toks)}{/if}{/each}{:else if toks}{@render run(toks)}{:else}{text}{/if}
