<script lang="ts">
  // THREAD-07: the change an edit request asks to make, as a diff inside its card: the file's own line numbers where
  // the engine could read the file, removed lines then added, the words of a long line wrapped, at most 400 lines
  // with how many more there are. On a phone one gutter, as the review has it (UI-RULES.md 13).
  import type { DiffLine } from '../../protocol/types';
  import { n0 } from '../../words';
  import { WK } from '../../words-cards';

  import CodeLine from '../../code/CodeLine.svelte';
  let { lines, more = 0, phone = false, file }: { lines: DiffLine[]; more?: number; phone?: boolean; file?: string } = $props();
  const sign = (k: DiffLine['kind']) => (k === 'add' ? '+' : k === 'del' ? '−' : ' ');
  // Every line added and none kept: a new file, said once above it rather than a column of plus signs.
  const fresh = $derived(!file && lines.length > 0 && lines.every((l) => l.kind === 'add' || l.kind === 'hunk'));
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (scrollable diff region) -->
<div class="adiff" class:one={phone} role="region" tabindex="0" aria-label={file || WK.change}>
  {#if fresh}<div class="anew">{WK.newFile}</div>{/if}
  {#each lines as l, i (i)}
    {#if l.kind === 'hunk'}
      {#if !fresh}<div class="ahk">{l.text}</div>{/if}
    {:else}
      <div class="al {l.kind}">
        {#if phone}<span class="no">{l.new ?? l.old ?? ''}</span>{:else}<span class="no">{l.old ?? ''}</span><span class="no">{l.new ?? ''}</span>{/if}<span class="sg">{sign(l.kind)}</span><span class="tx">{#if file}<CodeLine text={l.text || ' '} lang={file} />{:else}{l.text || ' '}{/if}</span>
      </div>
    {/if}
  {/each}
  {#if more > 0}<div class="amore">{WK.changeMore(n0(more))}</div>{/if}
</div>
