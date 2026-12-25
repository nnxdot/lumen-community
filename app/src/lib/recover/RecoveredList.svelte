<script lang="ts">
  // Round 16 (recover): Settings → Health's "Recovered by itself": what this device's app and the engine set right on
  // their own, newest first, each with when. The engine's come in Health's own list (`did`, check `recovered`); this
  // device's are kept here (log.ts). Drawn in Health's own look (its `hldid` list).
  import { onDestroy } from 'svelte';
  import type { DidEntry } from '../protocol/types';
  import { WRC } from './words-recover';
  import { clearRecovered, onRecovered, recoveredHere } from './log';

  // Round 23 (lane health): `hideEmpty` draws nothing while there is nothing to list (Health's card shows it when there
  // is one, as drawn).
  let { engine, day, hideEmpty = false }: { engine: DidEntry[]; day: (at: number) => string; hideEmpty?: boolean } = $props();
  let mine = $state.raw(recoveredHere());
  onDestroy(onRecovered(() => (mine = recoveredHere())));
  let all = $state(false);
  const list = $derived(
    [...engine.map((d) => ({ id: d.id, at: d.at, words: d.words, here: false })), ...mine.map((r) => ({ ...r, here: true }))].sort((a, b) => b.at - a.at),
  );
  const shown = $derived(all ? list : list.slice(0, 5));
</script>

{#if list.length || !hideEmpty}
<div class="hldid rcvlist" data-recovered={list.length}>
  <span class="hlsub">{WRC.recoveredHead}</span>
  {#if !list.length}
    <p class="hlnone">{WRC.recoveredNone}</p>
  {:else}
    <ul>
      {#each shown as r (r.id)}
        <li><time class="num">{day(r.at)}</time><span><em>{r.here ? WRC.here : WRC.engine}</em> {r.words}</span></li>
      {/each}
    </ul>
    <div class="rcvfoot">
      {#if list.length > 5 && !all}<button class="lk k" onclick={() => (all = true)}>{WRC.showAll(list.length)}</button>{/if}
      {#if mine.length}<button class="lk k" onclick={() => clearRecovered()}>{WRC.clear}</button>{/if}
    </div>
  {/if}
</div>
{/if}

<style>
  .rcvfoot {
    display: flex;
    gap: 14px;
    margin-top: 4px;
  }
  .rcvlist em {
    font-style: normal;
    font-weight: 600;
    color: var(--color-tx);
  }
</style>
