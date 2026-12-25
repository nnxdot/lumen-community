<script lang="ts">
  import { teamViews } from '../teams/enabled';
  // A thread on a phone as a conversation, with the composer at the bottom that the keyboard lifts.
  import { useApp } from '../state/context';
  import Recover from '../recover/Recover.svelte';
  import Icon from '../ui/Icon.svelte';
  import Face from '../ui/Face.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import Conversation from '../screens/Conversation.svelte';
  import FindBar from '../newthread/FindBar.svelte';
  import Composer from '../screens/Composer.svelte';
  import Beam from '../ui/Beam.svelte';
  import { cometColour } from '../ui/comet';
  import OfflineLine from '../offline/OfflineLine.svelte';
  import OfflineHead from '../offline/OfflineHead.svelte';
  import { awayNow } from '../offline/reach';
  import { farSend } from '../devices/far';
  import { W } from '../words';
  import { WP } from '../words-phone';
  import type { Component } from 'svelte';
  import { term } from '../terminal/pane.svelte';
  import { loadPage } from '../terminal/load';
  import { pvPage, loadPage as loadPreviewPage } from '../preview/open.svelte';
  import { fs, loadPage as loadFilesPage } from '../screens/files/open.svelte';
  import BarState from './BarState.svelte';
  import BoatChip from '../boat/BoatChip.svelte';
  import ListToggle from '../screens/bar/ListToggle.svelte';
  import { boxRoom } from '../screens/compose/room';
  import { sidePane } from '../screens/side/pane.svelte';
  // Round 25 (lane feel, item 6): the strip under the box is the page's ground.
  import './r25-feel.css';

  // asked: a request opened from the Inbox as its thread (PPage). Round 26 (Sam's 33): no "Back to the inbox" over the
  // box any more (lane thread's PNextPill): the head's arrow is the way back.
  let { id, fold = false, decision = false, asked: _asked = false }: { id: string; fold?: boolean; decision?: boolean; asked?: boolean } = $props();
  import {teamRoute} from '../teams/route.svelte';
  const app = useApp();
  const sharing = teamRoute(app);
  let dock = $state<import('svelte').Snippet>();
  let reading = $state<string | null>(null);
  const s = $derived(app.shells.get(id));
  // Round 26 (33): while its computer is away the head says Offline, one line under it says since when (OfflineLine,
  // which says it for another computer of the set too, so Far's notice is not drawn here), and the box queues.
  const away = $derived(!!awayNow(app, id));
  const face = $derived(app.face(s?.agentId));
  // The thread's terminal, as a page over it (More, Terminal), loaded the first time.
  const termPage = $derived(term.page === id && app.has('terminal'));
  let TermPage = $state.raw<Component<{ id: string }> | null>(null);
  $effect(() => {
    if (termPage && !TermPage) void loadPage().then((c) => (TermPage = c));
  });
  $effect(() => () => {
    if (term.page === id) term.page = null;
  });
  // PREVIEW.md: the thread's preview, as a page over it (More, Preview), loaded the first time.
  const pvShown = $derived(pvPage.id === id && app.has('preview'));
  let PvPage = $state.raw<Component<{ id: string }> | null>(null);
  $effect(() => {
    if (pvShown && !PvPage) void loadPreviewPage().then((c) => (PvPage = c));
  });
  $effect(() => () => {
    if (pvPage.id === id) pvPage.id = null;
  });
  // The thread's files, as a page over it (More, Files), loaded the first time.
  const fsShown = $derived(fs.page === id && app.has('files-panel'));
  let FsPage = $state.raw<Component<{ id: string }> | null>(null);
  $effect(() => {
    if (fsShown && !FsPage) void loadFilesPage().then((c) => (FsPage = c));
  });
  $effect(() => () => {
    if (fs.page === id) fs.page = fs.file = null;
  });
</script>

{#if termPage}
  {#if TermPage}<TermPage {id} />{/if}
{:else if pvShown}
  {#if PvPage}<PvPage {id} />{/if}
{:else if fsShown}
  {#if FsPage}<FsPage {id} />{/if}
{:else}
{#if !(teamViews && sharing.id === id && !app.guest && !app.client)}
<div class="pnav r14t" class:reading-head={reading === id} class:quiet-head={!away && s?.run !== 'working' && s?.run !== 'waiting' && s?.run !== 'failed'}>
  <div class="rowx">
    {#if fold}
      <!-- Round 9 (p1): the title, and while the agent works one plain line under it, not a pill that cuts its words. -->
      <ListToggle fold />
      <span class="who fwho">{#if s && app.isBot(s.agentId)}<Face size="who" mark={face.mark} colour={face.colour} />{:else}<ProjectIcon project={app.project(s?.projectId)} size={20} />{/if}<span class="fwt"><span class="wl bidi ell" class:unt={!s?.title}>{s?.title || W.untitled}</span><BarState {id} /></span></span>
      {#if decision && app.view === 'thread'}<button class="btn out k" onclick={() => app.back()}>{WP.back}</button>{/if}
      <BoatChip threadId={id} compact />
      <button class="rb k" aria-label={W.more} aria-expanded={app.sheet === 'tmore'} onclick={() => app.openSheet('tmore')}><Icon name="ellipsis" size={19} /></button>
    {:else}
      <button class="rb k" aria-label={WP.back} onclick={() => app.back()}><Icon name="chevron-left" size={19} /></button>
      <!-- Round 14 (18): the title and its state live in the bar; the thread has no head block of its own on a phone. -->
      <span class="ttl">
        <h1 class="ell bidi" class:unt={!s?.title}>{s?.title || W.untitled}</h1>
        {#if away}<OfflineHead {id} />{:else}<BarState {id} />{/if}
      </span>
      <BoatChip threadId={id} compact />
      <button class="rb k" aria-label={W.more} aria-expanded={app.sheet === 'tmore'} onclick={() => app.openSheet('tmore')}><Icon name="ellipsis" size={19} /></button>
    {/if}
  </div>
</div>
<OfflineLine {id} />
{/if}
{#if teamViews && sharing.id === id && !app.guest && !app.client}
  {#key id}{#await teamViews.workspace() then Teams}<Teams.default {id} {fold} close={()=>sharing.id=''} />{/await}{/key}
{:else}
<div class="pdet pconv">
  <!-- Round 16 (recover): the conversation in a boundary of its own (Recover.svelte), as on a computer. -->
  {#key id}<FindBar {id} /><Recover name="The conversation" fill><Conversation {id} bind:dock onreading={active => reading = active ? id : null} /></Recover>{/key}
</div>
<div class="pcomp" use:boxRoom>{#key id}{@render dock?.()}<Beam active={s?.run === 'working'} colour={cometColour(s?.agentId, app.isBot(s?.agentId))}>{#if app.guest}{#await import('../terms/CommentBox.svelte') then m}<m.default {id} />{/await}{:else}<Composer {id} off={farSend(app, id)} />{/if}</Beam>{/key}</div>
{/if}
{/if}
<!-- Round 9 (THREAD-29): the thread's side chat as a page over it, and Share as a secret gist's question. -->
{#if sidePane.owner === id || sidePane.gist === id}{#await import('../screens/side/SidePage.svelte') then M}<M.default {id} />{/await}{/if}
