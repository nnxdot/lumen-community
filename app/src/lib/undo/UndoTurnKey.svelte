<script lang="ts">
  // Undo This Turn on a message (PROTOCOL-2.md, "Undo This Turn"): on one of the person's messages, the turn it
  // started; on a reply, the turn it belongs to. On a computer an icon in the message's bar, on a phone or a Fold a key
  // of words in its row; asked first (UndoTurnAsk). Not offered in a bot's chat, nor where the engine has no undo-turn.
  import type { AgentEntry, UserEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { promptOf } from './key.svelte';
  import { WUN } from '../words-undo';

  let { id, e, bar = false, working = false }: { id: string; e: UserEntry | AgentEntry; bar?: boolean; working?: boolean } = $props();
  const app = useApp();
  const entries = $derived(app.detail?.id === id ? app.detail.entries : []);
  const prompt = $derived(app.has('undo-turn') ? promptOf(entries, e.id) : undefined);
  let asking = $state(false);
</script>

{#if prompt}
  {#if bar}
    <button class="mbk k" aria-label={WUN.undoTurn} aria-disabled={working} data-tip={working ? WUN.working : WUN.undoTurn} onclick={() => !working && (asking = true)}><Icon name="undo-2" size={15} /></button>
  {:else}
    <button class="lk k" aria-disabled={working} data-tip={working ? WUN.working : undefined} onclick={() => !working && (asking = true)}><Icon name="undo-2" size={13} />{WUN.undoTurnRow}</button>
  {/if}
  {#if asking}
    <!-- Loaded the first time it is asked, so the first script does not carry it. -->
    {#await import('./UndoTurnAsk.svelte') then M}
      <M.default {id} {prompt} {entries} onDone={() => (asking = false)} />
    {/await}
  {/if}
{/if}
