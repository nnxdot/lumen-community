<script lang="ts">
  // Schedules on a computer, in the place of the list and the detail: the schedules on the left, the chosen one on
  // the right with its runs; making and changing one in a dialog.
  import { dragRegion } from '../shell/window.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WS } from '../words-schedules';
  import SchedList from './SchedList.svelte';
  import SchedDetail from './SchedDetail.svelte';
  import SchedEditDialog from './SchedEditDialog.svelte';
  import { pause } from './act';
  import PlaceBar from '../places/PlaceBar.svelte';
  import ListFoot from '../places/ListFoot.svelte';

  let { showSideKey = false }: { showSideKey?: boolean } = $props();
  const app = useApp();
  const sc = app.schedules;
  const n = $derived(sc.list?.length ?? 0);
  void sc.opened();
  // The first one is chosen when none is.
  $effect(() => {
    if (!sc.sel && sc.list?.length) sc.sel = sc.list[0].id;
  });
</script>

<section class="schplace" aria-label={WS.title}>
  <div class="schcol">
    <!-- Round 10: the places' title row; the page's own keys in the row under it, where the lists have their filters. -->
    <PlaceBar />
    <div class="pl-filt schlh">
      <span class="pl-sp"></span>
      {#if n}<button class="ib k" aria-label={sc.paused ? WS.resumeAll : WS.pauseAll} data-tip={sc.paused ? WS.resumeAll : WS.pauseAll} class:on={sc.paused} onclick={() => pause(app, undefined, !sc.paused)}><Icon name={sc.paused ? 'play' : 'circle-pause'} /></button>{/if}
      <button class="ib k" aria-label={WS.newSchedule} data-tip={WS.newSchedule} onclick={() => (sc.edit = {})}><Icon name="plus" /></button>
    </div>
    <SchedList />
    <ListFoot />
  </div>
  <div class="schright">
    <div class="dh" data-tauri-drag-region={dragRegion}></div>
    {#if sc.sel && sc.get(sc.sel)}
      {#key sc.sel}<SchedDetail id={sc.sel} />{/key}
    {:else if n}
      <p class="schpick">{WS.pick}</p>
    {/if}
  </div>
</section>
{#if sc.edit}<SchedEditDialog />{/if}
