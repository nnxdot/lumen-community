<script lang="ts">
  // Read a reply aloud (PLATFORM-22, THREAD-11): a key in a reply's keys where this device has a voice of its own;
  // pressed again, or while it reads, it stops. A computer's bar of icons, or a phone's row of words.
  import type { AgentEntry } from '../protocol/types';
  import { voice } from './voice.svelte';
  import { WV } from './words-voice';
  import VIcon from './VIcon.svelte';

  let { e, bar = false, botId }: { e: AgentEntry; bar?: boolean; botId?: string } = $props();
  $effect(() => {
    void voice.load();
  });
  const can = $derived(voice.caps?.speak.ok === true && !!e.text.trim());
  const now = $derived(voice.reading === e.id);
  const label = $derived(now ? WV.stopReading : WV.readAloud);
</script>

{#if can}
  {#if bar}
    <button class="mbk k vread" class:on={now} aria-label={label} aria-pressed={now} data-tip={label} onclick={() => void voice.read(e.id, e.text, botId)}><VIcon name={now ? 'square' : 'volume-2'} size={15} /></button>
  {:else}
    <button class="lk k vread" class:on={now} aria-pressed={now} onclick={() => void voice.read(e.id, e.text, botId)}><VIcon name={now ? 'square' : 'volume-2'} size={13} />{label}</button>
  {/if}
{/if}
