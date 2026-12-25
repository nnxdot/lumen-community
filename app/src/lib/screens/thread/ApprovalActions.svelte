<script lang="ts">
  import type { Snippet } from 'svelte';
  import Icon from '../../ui/Icon.svelte';
  import { W } from '../../words';
  import { WT10 } from './words-r10';

  // Keep the scope selector attached to Allow. Calls and side chats only grant one use.
  let { surface, decide, scoped, busy = false, keyboard = false }: {
    surface: 'thread' | 'call' | 'side';
    decide: (decision: 'allow' | 'deny') => void;
    scoped?: Snippet;
    busy?: boolean;
    keyboard?: boolean;
  } = $props();
</script>

<div class={surface === 'thread' ? 'r10keys' : surface === 'call' ? 'vkeys2' : 'keys'} data-approval={surface}>
  {#if scoped}
    {@render scoped()}
  {:else}
    <button class="btn pri allow k" disabled={busy} onclick={() => decide('allow')}><Icon name="circle-check" size={15} />{W.allowKey('once')}</button>
  {/if}
  <button class={scoped ? 'r10deny k' : 'btn out deny k'} disabled={busy}
    aria-label={keyboard ? WT10.withKey(W.deny, 'Ctrl+Shift+D') : W.deny}
    aria-keyshortcuts={keyboard ? 'Control+Shift+D' : undefined}
    data-tip={keyboard ? W.deny + '|Ctrl+Shift+D' : undefined}
    onclick={() => decide('deny')}><Icon name="circle-x" size={scoped ? 18 : 15} />{W.deny}</button>
</div>

<style>
  [data-approval="thread"] { margin-top:10px; }
  [data-approval="thread"] :global(.r10split) { height:auto; align-items:center; min-width:0; }
  [data-approval="thread"] :global(.r10allow.k) {
    min-height:40px; height:auto; padding-block:7px; white-space:normal; overflow-wrap:anywhere; justify-content:center;
  }
  [data-approval="thread"] button.r10deny { min-height:40px; }
  [data-approval="thread"] :global(.r10arrow.k) { min-width:40px; min-height:40px; justify-content:center; }
  :global(.ph .r10ask) [data-approval="thread"] { flex-wrap:wrap; }
  :global(.ph) [data-approval="side"] button { min-height:44px; }
  :global(.ph .r10ask) [data-approval="thread"] :global(.r10split) { min-width:0; height:auto; flex:1 1 165px; }
  :global(.ph .r10ask) [data-approval="thread"] :global(.r10allow.k) {
    min-width:0; height:auto; min-height:44px; white-space:normal; overflow-wrap:anywhere; padding:6px 10px;
  }
  :global(.ph .r10ask) [data-approval="thread"] button.r10deny { min-height:44px; padding-inline:10px; flex:1 0 auto; justify-content:center; }
</style>
