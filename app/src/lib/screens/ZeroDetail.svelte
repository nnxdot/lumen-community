<script lang="ts">
  import { dragRegion } from '../shell/window.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { FirstAgents } from '../state/lazy.svelte';
  import ListKey from './ListKey.svelte';
  import { listOut, listPage } from './list-side.svelte';

  const app = useApp();
  // Round 11: with the list hidden, its key is here too, so a pointer can bring it back.
  const lk = $derived(listPage(app) && listOut());
  const anything = $derived(app.need.length + app.changed.length > 0);
  // The list showing is empty while others are not: say where there is something, rather than "pick" from nothing.
  const listEmpty = $derived(!app.listOrder().length);
  // Round 26 (the checks before build 17): at start, before the engine has said what there is, the bar is the height
  // of the thread's head that follows it on a computer (56 px, lane head's two lines) and names nothing: it used to
  // say "Inbox zero" at 46 px for the first frames, then grow as the thread's head came.
  const starting = $derived(app.status !== 'open' && !app.shells.size);
  $effect(() => {
    if (app.firstRun) void FirstAgents.get();
  });
</script>

{#if app.firstRun}
  <div class="dh" class:lsk={lk} data-tauri-drag-region={dragRegion}>{#if lk}<ListKey />{/if}<div class="crumb"><b>{W.gettingStarted}</b></div></div>
  <div class="db">
    <div class="in">
      {#if FirstAgents.c}<FirstAgents.c intro />{/if}
    </div>
  </div>
{:else if anything}
  <div class="dh" class:lsk={lk} data-tauri-drag-region={dragRegion}>{#if lk}<ListKey />{/if}</div>
  <div class="db">
    <div class="none">
      <Icon name="inbox" size={22} />
      {#if listEmpty}
        <span>{W.emptyHere}</span>
        {#if app.needCount}<button class="btn out k" onclick={() => app.setNav('inbox')}>{W.goNeeds(app.needCount)}</button>
        {:else}<button class="btn out k" onclick={() => app.setInboxScope('All')}>{W.seeAll}</button>{/if}
      {:else}
        <span>{W.pick}</span>
      {/if}
    </div>
  </div>
{:else}
  <!-- Round 9 (drawing p3): inbox zero said once, here, with the list's own count (ZeroPage), loaded when first shown. -->
  <div class="dh" class:dh26={starting && app.layout === 'computer'} class:lsk={lk} data-tauri-drag-region={dragRegion}>{#if lk}<ListKey />{/if}{#if !starting}<div class="crumb"><b>{W.zeroTitle}</b></div>{/if}</div>
  <div class="db">
    <div class="in">
      <!-- Only once the engine has said what there is: before that every list is empty, and it is not inbox zero. -->
      {#if app.status === 'open'}{#await import('./ZeroPage.svelte') then M}<M.default />{/await}{/if}
    </div>
  </div>
{/if}
