<script lang="ts">
  import type { Entry, NoticeEntry } from '../../protocol/types';
  import Icon from '../../ui/Icon.svelte';
  import { folded, setFold } from '../steps/folds.svelte';
  import { priorPrompts } from './timeline';

  let { id, e, entries }: { id: string; e: NoticeEntry; entries?: readonly Entry[] } = $props();
  const open = $derived(folded(id, e.id, 'context') ?? false);
  const prompts = $derived(open && entries ? priorPrompts(entries, e) : []);
  const stamp = $derived(new Date(e.at));
  const parts = $derived(e.detail?.trim().split(/\n+/) ?? []);
</script>

<div class="context-receipt">
  <button class="k" aria-expanded={open} onclick={() => setFold(id, e.id, 'context', !open)}>
    <Icon name="clock" size={15} />
    <span>{parts[0] || 'Context compacted'}</span>
    <time datetime={stamp.toISOString()}>{stamp.toLocaleTimeString(undefined, {hour:'numeric',minute:'2-digit'})}</time>
    <Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} />
  </button>
  {#if open}
    <div class="details">
      {#if parts.length > 1}
        <p class="bidi">{parts.slice(1).join('\n')}</p>
      {:else}
        <p>The agent condensed earlier context. The original messages are still in the conversation.</p>
      {/if}
      {#if prompts.length}
        <b>Earlier messages from you</b>
        {#each prompts as prompt, i (i)}<p class="excerpt bidi">{prompt}</p>{/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  .context-receipt { margin:10px 0; border-radius:var(--radius-soft); background:var(--color-s1); color:var(--color-m1); font:400 12.5px/1.5 var(--font-sans); overflow-wrap:anywhere; }
  .context-receipt button { display:flex; width:100%; align-items:center; gap:8px; padding:8px 10px; text-align:start; min-height:44px; white-space:normal; background:none; border:0; border-radius:inherit; color:inherit; font:inherit; }
  button span { flex:1; min-width:0; font-weight:560; color:var(--color-tx); }
  time { font-size:11.5px; }
  .details { border-top:1px solid var(--color-rule); padding:10px 12px; }
  p { margin:0; white-space:pre-wrap; }
  b { display:block; margin-top:10px; font-weight:600; }
  .excerpt { margin-top:6px; border-inline-start:2px solid var(--color-line); padding-inline-start:9px; }
</style>
