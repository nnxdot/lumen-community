<script lang="ts">
  // The open Fold: on the left page the places' strip (round 14; it was an 80 px rail) and the list; the seam; on the right page the detail. A tapped
  // row is selected in place and the right page changes at once. Split at the hinge where the page knows it.
  import { onMount } from 'svelte';
  import { useApp } from '../state/context';
  import { CommandMenu, SettingsPage, SchedulesPage, SpendPage } from '../state/lazy.svelte';
  import PaneGrip from './PaneGrip.svelte';
  import FoldSeam from '../ui/FoldSeam.svelte';
  import Icon from '../ui/Icon.svelte';
  import Toast from './PToast.svelte';
  import FoldStrip from './FoldStrip.svelte';
  import ListFoot from '../places/ListFoot.svelte';
  import './foot18.css';
  import PList from './PList.svelte';
  import PPage from './PPage.svelte';
  import Sheets from './Sheets.svelte';
  import { BotsPage, FirstAgents, ReviewFiles, GitPlace, NewPage } from '../state/lazy.svelte';
  import { installPhone } from './phone-root';
  import { WP } from '../words-phone';
  import type { Shell } from '../shell/types';
  import { picked } from '../state/pick.svelte';
  import VoiceSlot from '../voice/Slot.svelte';
  import GhPageSlot from '../screens/git/GhPageSlot.svelte';
  import { live as voiceLive } from '../voice/slots.svelte';
  import { split } from '../screens/side/split-ids.svelte';
  import { foldList, holdFoldBack } from './fold-list.svelte';
  import { posture } from './posture.svelte';
  import './fold-list.css';

  let { shell, onLeave }: { shell?: Shell; onLeave?: (why: 'forgot' | 'removed' | 'unpaired' | 'demo') => void } = $props();
  const app = useApp();
  let settingsPane = $state<HTMLDivElement>();
  let root: HTMLDivElement | undefined = $state();
  $effect(() => {
    if (app.settingsTab) void SettingsPage.get();
    if (app.firstRun) void FirstAgents.get();
    if (app.nav === 'schedules') void SchedulesPage.get();
    if (app.nav === 'spend') void SpendPage.get();
    if (app.newOpen) void NewPage.get();
  });
  let h: ReturnType<typeof installPhone> | undefined;
  onMount(() => {
    h = installPhone(app, () => root);
    document.body.dataset.layout = 'fold';
    return () => {
      h?.destroy();
      if (document.body.dataset.layout === 'fold') delete document.body.dataset.layout;
    };
  });
  $effect(() => {
    void app.depth;
    h?.sync();
  });
  // Round 26 (item 32): the thread's head key hides the list so a thread fills the screen; only while a thread shows
  // on the right page (a hidden list beside nothing would leave no way back but Back). Back brings it back.
  const thread = $derived(!split.ids.length && !app.settingsTab && !(app.newOpen && app.newThread) && app.view !== 'git' && app.view !== 'bots' && app.nav !== 'schedules' && app.nav !== 'spend' && app.nav !== 'machines' && !(picked.size > 1 && app.nav === 'inbox') && !!app.sel && app.view !== 'devices' && app.view !== 'new');
  // In book mode the pages still meet on the fold (posture.svelte.ts): the list stays, and the key is not drawn.
  const out = $derived(foldList.hidden && thread && posture.kind !== 'book');
  $effect(() => {
    holdFoldBack(out);
  });
  onMount(() => () => holdFoldBack(false));
</script>

<div class="fd" class:lsout={out} bind:this={root} data-dev="fold">
  <div class="half ph l">
    {#if app.settingsTab}
      {#if SettingsPage.c}<SettingsPage.c side="index" opposite={settingsPane} />{/if}
    {:else}
    <!-- Round 14 (24): the places in one strip across the list's head, no rail. -->
    <FoldStrip />
    <div class="flcol f14">{#if app.view === 'git'}{#if GitPlace.c}<GitPlace.c part="list" />{/if}{:else if split.ids.length && app.nav !== 'review' && app.nav !== 'machines'}{#await import('../screens/side/FoldSplit.svelte') then M}<M.default page="left" />{/await}{:else if app.view === 'bots'}{#if BotsPage.c}<BotsPage.c part="list" />{/if}{:else if app.nav === 'schedules'}{#if SchedulesPage.c}<SchedulesPage.c side="left" />{/if}{:else if app.nav === 'spend'}{#if SpendPage.c}<SpendPage.c side="left" />{/if}{:else if app.review?.columnShown && ReviewFiles.c}<ReviewFiles.c fold />{:else}<PList fold />{/if}</div>
    <div class="ffoot"><ListFoot fold /></div>
    {/if}
  </div>
  <FoldSeam />
  {#if !out && !app.settingsTab}<PaneGrip />{/if}
  <div class="half ph r">
    {#if split.ids.length && !app.settingsTab && app.nav !== 'review' && app.nav !== 'machines'}
      <!-- Round 9 (SHELL-11, PANELS-50): Side by Side, a thread on each page. -->
      {#await import('../screens/side/FoldSplit.svelte') then M}<M.default page="right" />{/await}
    {:else if app.settingsTab}
      {#if SettingsPage.c}<SettingsPage.c side="detail" bind:pane={settingsPane} />{/if}
    {:else if app.newOpen && app.newThread}
      <!-- Round 25 (lane draft): New thread on the right page, where a thread opens. -->
      {#if NewPage.c}<NewPage.c fold />{/if}
    {:else if app.view === 'git'}
      {#if GitPlace.c}<GitPlace.c part="detail" />{/if}
    {:else if app.view === 'bots'}
      {#if BotsPage.c}<BotsPage.c part="detail" />{/if}
    {:else if app.nav === 'schedules'}
      {#if SchedulesPage.c}<SchedulesPage.c side="right" />{/if}
    {:else if app.nav === 'spend'}
      {#if SpendPage.c}<SpendPage.c side="right" />{/if}
    {:else if app.nav === 'review' && !app.sel && app.has('review-board')}
      {#await import('../screens/review/ReviewOverview.svelte') then M}<M.default />{/await}
    {:else if app.nav === 'review' && !app.sel}
      <div class="none">
        <Icon name="git-pull-request" size={24} />
        <strong>GitHub Review</strong>
        <span>Choose an item from the board.</span>
      </div>
    {:else if app.nav === 'machines'}
      <div class="none more-detail">
        <Icon name="settings" size={24} />
        <strong>{app.machineName || app.machines.find(m => m.self)?.name || 'More'}</strong>
        <span>Choose an item on the left.</span>
        <button class="btn out k" onclick={() => app.openSettings()}>Settings</button>
      </div>
    {:else if picked.size > 1 && app.nav === 'inbox'}
      <!-- Round 9 (SHELL-05): several picked. -->
      <div class="pdet">{#await import('../screens/BulkDetail.svelte') then M}<M.default fold />{/await}</div>
    {:else if app.sel && app.view !== 'devices' && app.view !== 'new'}
      <PPage id={app.sel} view={app.view} fold asked={app.reviewAsk?.id === app.sel} />
    {:else if app.firstRun}
      <div class="pdet firsta">{#if FirstAgents.c}<FirstAgents.c intro />{/if}</div>
    {:else if app.nav === 'inbox' && app.inboxScope === 'Inbox' && !app.need.length && !app.changed.length && app.status === 'open'}
      <!-- Round 9 (drawing p5): inbox zero on the right page, the left page the list from its top. -->
      <div class="pdet">{#await import('../screens/ZeroPage.svelte') then M}<M.default fold />{/await}</div>
    {:else}
      <div class="none"><Icon name="inbox" size={22} /><span>{WP.nothingOpen}</span></div>
    {/if}
    <GhPageSlot />
    {#await import('../addons-phone/Slot.svelte') then m}<m.default fold />{/await}
    <Sheets {shell} {onLeave} />
    {#if voiceLive.call}<VoiceSlot part="room" />{/if}
    <Toast />
  </div>
</div>
{#if CommandMenu.c}
  <CommandMenu.c />
{/if}
