<script lang="ts">
  import { onDestroy } from 'svelte';
  import { useApp } from '../../state/context';
  import { W } from '../../words';
  import { WW } from '../../words-work';
  import { closeSide, sidesOf } from './side.svelte';
  import { WSD } from './words-side';
  import './side.css';

  // Keyed by id. Only request the existing thread, never create a chat as a fallback.
  let { id, touch = false }: { id: string; touch?: boolean } = $props();
  const sides = sidesOf(useApp());
  // svelte-ignore state_referenced_locally
  const sid = id;
  const view = sides.hold(sid, true);
  onDestroy(() => sides.release(sid));
</script>

<div class={touch ? 'sdpg' : 'sdw'} role="dialog" aria-label={WSD.sideChat} aria-modal={touch}>
  <div class="sdload">
    <span role="status">{view.error ? WW.loadFailed : WW.loadingThread}</span>
    {#if view.error}<button class="lk k" onclick={() => sides.retry(sid)}>{W.retry}</button>{/if}
    <button class="lk k" onclick={closeSide}>{WSD.close}</button>
  </div>
</div>
