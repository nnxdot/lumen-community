<script lang="ts">
  // The Bots tab's chat list (round 9's drawings): one row per bot, a search over the bots and what they said, the
  // line on what bots do, Pause all as a key beside the search (round 14) and New bot as the one + (round 13). A phone's page with its large title and the tab bar; a Fold's left
  // page; a computer's middle column while she is in Bots.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Mark from '../ui/Mark.svelte';
  import TabBar from '../phone/TabBar.svelte';
  import { W } from '../words';
  import BotOverview from './BotOverview.svelte';
  import type { Section } from './overview';
  import BotFace from './BotFace.svelte';
  import BotRow from './BotRow.svelte';
  import { bots } from './bots.svelte';
  import { when } from './when';
  import { WBT } from './words-bots';
  import { WBU } from './words-botsui';
  import { WB14 } from './words-r14';
  import type { BotSearchHit } from '../protocol/types';
  import PlaceBar from '../places/PlaceBar.svelte';
  import ListFoot from '../places/ListFoot.svelte';
  import { listSide } from '../screens/list-side.svelte';

  let { showSideKey = false }: { showSideKey?: boolean } = $props();
  const app = useApp();
  const b = bots(app);
  const kind = $derived(app.layout);
  let headerHeight = $state(0);
  let scrollArea = $state<HTMLElement>();
  const listing = $derived(b.scope === null);
  const q = $derived(listing ? b.query.trim().toLowerCase() : '');
  const shown = $derived(q ? b.list.filter((x) => [x.name,app.agentName(x.agentId),x.model].some(t => t?.toLowerCase().includes(q))) : b.list);
  const said = $derived(listing && b.hits ? b.hits.filter((h) => h.threadId) : []);
  const memory = $derived(listing && b.hits ? b.hits.filter((h) => h.file) : []);
  // Round 13: choosing a bot or New bot puts away the list shown over a narrow window, as a thread chosen does.
  function open(id: string) {
    b.endSearch();
    b.open(id, 'chat');
    listSide.peek = false;
  }
  function newBot() {
    b.endSearch();
    b.open(null);
    b.making = true;
    listSide.peek = false;
  }
  function navigate(section: Section) {
    if (scrollArea) scrollArea.scrollTop = 0;
    b.overview(section);
    listSide.peek = false;
  }
  const nameOf = (h: BotSearchHit) => b.find(h.botId)?.name ?? WBT.bot;
</script>


{#snippet field()}
  {#if b.loaded && (b.section !== 'Today' || b.sel || b.making || q)}
    <button class="lk k back-today" onclick={() => navigate('Today')}><Icon name="chevron-left" size={14}/>Today</button>
  {/if}
  <!-- Round 14 (Sam's 11): Pause all is a pause key beside the search, not a line alone at the list's foot. -->
  <div class="bfrow">
    <label class="bsearch">
      <Icon name="search" size={kind === 'phone' ? 17 : 15} />
      <input type="search" placeholder={WBU.search} aria-label={WBU.search} value={listing ? b.query : ''} oninput={(e) => b.search((e.target as HTMLInputElement).value, null)} autocomplete="off" enterkeyhint="search" />
      {#if listing && b.query}<button class="bsx k" aria-label={WBU.closeSearch} onclick={() => b.endSearch()}><Icon name="x" size={14} /></button>{/if}
    </label>
    {#if b.loaded && b.list.length}
      <button class="ib k bpk" class:on={b.paused} aria-pressed={b.paused} aria-label={b.paused ? WB14.resumeAll : WB14.pauseAll} data-tip={b.paused ? WB14.resumeAll : WB14.pauseAll} onclick={() => b.pause(!b.paused)}><Icon name={b.paused ? 'play' : 'circle-pause'} size={kind === 'computer' ? 17 : 20} /></button>
    {/if}
  </div>
{/snippet}

{#snippet rows()}
  {#if b.paused}<p class="botsnote" role="status"><Icon name="circle-pause" size={14} />{WBT.paused}</p>{/if}
  {#if b.loaded}
    <div class="brows" role="list" aria-label={WBT.bots}>
      {#each shown as x (x.id)}
        <div role="listitem"><BotRow bot={x} selected={kind !== 'phone' && x.id === b.sel && !b.making} onopen={() => open(x.id)} /></div>
      {/each}
    </div>
    {#if !b.list.length}
      <div class="bempty"><Icon name="bot" size={22} /><p>{WBT.emptyNone}</p><button class="btn pri k" onclick={newBot}><Icon name="plus" size={15} />{WBT.newBot}</button></div>
    {:else if q && !shown.length && b.hits && !b.hits.length}
      <p class="bnone">{WBU.noHits(b.query.trim())}</p>
    {/if}
    {#if said.length || memory.length}
      <div class="bhits">
        {#if said.length}
          <h3 class="bgh">{WBU.inWhatTheySaid}</h3>
          {#each said as h, i (h.entryId ?? i)}
            {@const bot = b.find(h.botId)}
            <button class="bhit k" onclick={() => b.openHit(h)}>
              {#if bot}<BotFace {bot} size="conv" />{/if}
              <span class="bht"><span class="bhn"><b class="ell bidi">{nameOf(h)}</b><time>{when(h.at, app.minute)}</time></span><span class="bhs bidi">{h.snippet}</span></span>
            </button>
          {/each}
        {/if}
        {#if memory.length}
          <h3 class="bgh">{WBU.inMemory}</h3>
          {#each memory as h, i (h.file ?? i)}
            <div class="bhit mem">
              <Icon name="bookmark" size={15} />
              <span class="bht"><span class="bhn"><b class="ell">{nameOf(h)} · <span class="mono">{h.file}</span></b></span><span class="bhs bidi">{h.snippet}</span></span>
            </div>
          {/each}
        {/if}
      </div>
    {:else if q && b.hits === null}
      <p class="bnone">{WBU.searching}</p>
    {/if}
    {#if b.list.length && !q}<p class="bfoot">{WBU.footer}</p>{/if}
  {/if}
{/snippet}

{#if kind === 'phone'}
  <div class="pnav bpnav" bind:offsetHeight={headerHeight}>
    <div class="rowx">
      <Mark size={24} />
      <span class="sr">{W.app}</span>
      <!-- Round 18 (lane shell, Sam's 01): no + of the page's own; the tab bar's + makes a bot here (TabBar). -->
    </div>
    <h1 class="lt">{WBT.bots}</h1>
    {@render field()}
  </div>
  <div class="plist blist" bind:this={scrollArea} style:top={headerHeight ? `calc(var(--sat) + ${headerHeight}px)` : undefined} aria-label={WBT.bots}>
    {#if q || b.section === 'My bots'}
      {@render rows()}
    {:else if b.loaded}
      {#key b.section}<BotOverview />{/key}
      {#if b.section === 'Today'}<h2 class="bgh">My bots</h2>{@render rows()}{/if}
    {/if}
    <div class="padl"></div>
  </div>
  <TabBar />
{:else if kind === 'fold'}
  <div class="fhead">
    <h1 class="lt ell">{WBT.bots}</h1>
    <!-- Round 18 (lane shell, Sam's 01): two + side by side; the strip's makes a bot here (FoldStrip), as a computer's
         place bar does, so the page has none of its own. -->
  </div>
  <div class="flist blist">
    {@render field()}
    {@render rows()}
  </div>
{:else}
  <section class="lst blst" aria-label={WBT.bots}>
    <!-- Round 10: the places' title row; the page's own key in the row under it, where the lists have their filters. -->
    <!-- Round 13: the title row's + is New bot here (its one way in; the second "New bot" key under it is gone). -->
    <PlaceBar newLabel={WBT.newBot} onnew={newBot} />
    <div class="blist cl">
      {@render field()}
      {@render rows()}
    </div>
    <ListFoot />
  </section>
{/if}
