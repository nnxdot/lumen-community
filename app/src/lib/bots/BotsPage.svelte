<script lang="ts">
  // Bots (docs/BOTS.md; round 9, "Bots as messaging"; round 13, the redrawn views). `list`: the chat list, a computer's
  // middle column and a Fold's left page. `detail`: the open bot, a computer's detail column and a Fold's right page:
  // its one head (BotHead) with Chat, Activity, Memory and Settings as tabs under it, and the tab. A phone (`all`): the list as
  // the Bots tab's page, a bot as a page of its own with the same tabs under its name. New bot is a page of its
  // own (NewBot). Opening it the first time makes Lumi (off) for the person.
  import { onMount } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import { dragRegion } from '../shell/window.svelte';
  import { slideIn } from '../phone/phone-root';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import BotChat from './BotChat.svelte';
  import BotActivity from './BotActivity.svelte';
  import BotSettings from './BotSettings.svelte';
  import BotOverview from './BotOverview.svelte';
  import BotMemory from './BotMemory.svelte';
  import ListKey from '../screens/ListKey.svelte';
  import './overview.css';
  import BotList from './BotList.svelte';
  import BotSheet from './BotSheet.svelte';
  import BotHead from './BotHead.svelte';
  import NewBot from './NewBot.svelte';
  import ComputerRow from '../computer/ComputerRow.svelte';
  import { bots } from './bots.svelte';
  import { WBT } from './words-bots';
  import { WBU } from './words-botsui';

  let { part = 'all', showSideKey = false }: { part?: 'all' | 'list' | 'detail'; showSideKey?: boolean } = $props();
  const app = useApp();
  const b = bots(app);
  const phone = $derived(app.layout === 'phone');
  const bot = $derived(b.bot);
  const listHere = $derived(part === 'list' || (part === 'all' && !b.sel && !b.making));
  onMount(() => {
    if (part === 'list') return void b.load();
    // Back on a phone and the system's Back: New bot or a bot to the list, then out.
    app.botsBack = () => {
      if (b.query && b.scope) return void b.endSearch(), true;
      if (b.making) return void (b.making = false), true;
      if (phone && b.sel) return void b.open(null), true;
      return false;
    };
    void b.load().then(() => {
      if (b.sel) b.open(b.sel, b.tab);
    });
    return () => {
      app.botsBack = undefined;
      b.endSearch();
      b.closeChat();
    };
  });
  $effect(() => {
    if (part === 'list') return;
    app.botsDepth = phone ? (b.making || b.sel ? 1 : 0) : 0;
    return () => (app.botsDepth = 0);
  });
  // Round 13: Activity's count in the head is what it told the person today, so its activity is read with the bot.
  $effect(() => {
    const id = bot?.id;
    if (id && part !== 'list' && !b.activity.has(id)) void b.loadActivity(id);
  });
  // A phone's slide: in from the right going deeper, from the left coming back; the tabs change in place.
  const depth = $derived(b.making || b.sel ? 1 : 0);
  let was = 0;
  let dir = $state(0);
  $effect.pre(() => {
    const d = depth;
    dir = d > was ? 1 : d < was ? -1 : 0;
    was = d;
  });
  let sheet = $state(false);
  function searchHere() {
    if (bot) b.search('', bot.id);
    b.open(bot?.id ?? null, 'chat');
    searching = true;
  }
  let searching = $state(false);
  $effect(() => {
    if (!b.scope) searching = false;
  });
</script>

{#snippet more()}
  {#if bot}
    <Menu label={WBU.more} tip={WBU.more} align="end">
      {#snippet button()}<Icon name="ellipsis" />{/snippet}
      <DropdownMenu.Item class="pi" onSelect={searchHere}><Icon name="search" />{WBU.searchOne(bot.name)}</DropdownMenu.Item>
      <DropdownMenu.Item class="pi" disabled={bot.run === 'working'} onSelect={() => b.fresh(bot.id)}><Icon name="square-pen" />{WBU.newConversation}</DropdownMenu.Item>
      {#if bot.earlier?.length}
        <DropdownMenu.Group>
          <DropdownMenu.GroupHeading class="pgh">{WBU.earlier}</DropdownMenu.GroupHeading>
          {#each bot.earlier.slice(0, 8) as t, i (t)}
            <DropdownMenu.Item class="pi" onSelect={() => (b.open(bot.id, 'chat'), b.openChat(t))}><Icon name="message-square-text" />{WBU.conversationN(i + 1)}</DropdownMenu.Item>
          {/each}
        </DropdownMenu.Group>
      {/if}
      <DropdownMenu.Item class="pi" onSelect={() => b.put({ id: bot.id, on: !bot.on })}><Icon name={bot.on ? 'circle-pause' : 'play'} />{bot.on ? WBU.turnOff : WBU.turnOn}</DropdownMenu.Item>
      <!-- r27-computer (76): the bot uses the computer at its own level unless she says otherwise here. -->
      {#if app.has('computer-use')}<ComputerRow botId={bot.id} level={bot.access} />{/if}
    </Menu>
  {/if}
{/snippet}

{#snippet tab()}
  {#if bot}
    {#if !bot.on && b.tab === 'chat'}<p class="botsnote">{WBT.offNote(bot.name)}<button class="lk k" onclick={() => b.put({ id: bot.id, on: true })}>{WBT.turnOn}</button></p>{/if}
    {#key bot.id + b.tab}
      {#if b.tab === 'chat'}
        <BotChat {bot} {searching} onsearchend={() => (searching = false)} />
      {:else if b.tab === 'activity'}
        <BotActivity {bot} />
      {:else if b.tab === 'memory'}
        <BotMemory {bot} />
      {:else}
        <BotSettings {bot} />
      {/if}
    {/key}
  {/if}
{/snippet}

{#if listHere}
  <BotList {showSideKey} />
{:else if phone}
  {#key depth}
    <div class="bots bphone" data-dev="phone" data-tab={b.tab} use:slideIn={dir}>
      {#if b.making}
        <NewBot />
      {:else if bot}
        <BotHead {bot} onback={() => app.back()} onmore={() => (sheet = true)} />
        <div class="bptab">{@render tab()}</div>
      {/if}
    </div>
  {/key}
  {#if sheet && bot}
    <BotSheet {bot} onclose={() => (sheet = false)} onsearch={searchHere} />
  {/if}
{:else}
  <div class="bots" data-dev={app.layout} data-tab={b.tab}>
    {#if b.making}
      <NewBot />
    {:else if bot}
      <BotHead {bot} {more} onmore={() => (sheet = true)} />
      {#if app.layout === 'fold'}<div class="bptab">{@render tab()}</div>{:else}{@render tab()}{/if}
      {#if sheet && app.layout === 'fold'}<BotSheet {bot} onclose={() => (sheet = false)} onsearch={searchHere} />{/if}
    {:else if b.loaded}
      <div class="dh bth lsk" data-tauri-drag-region={dragRegion}>
        {#if app.layout === 'computer'}<ListKey />{/if}
        <strong>{b.section}</strong>
      </div>
      <BotOverview />
    {:else}
      <div class="dh bth" data-tauri-drag-region={dragRegion}></div>
    {/if}
  </div>
{/if}
