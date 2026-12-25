<script lang="ts">
  // A thread's side chat (or a second opinion read in full) on a phone and a Fold: a page over the thread, with Back,
  // what it is and which thread it is about, and Start over (THREAD-29, PANELS-52). Also where "Share as a secret
  // gist?" asks on these screens. Mounted by the thread's page (PThread); nothing of it loads until it is opened.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { W } from '../../words';
  import { WP } from '../../words-phone';
  import SideConvo from './SideConvo.svelte';
  import GistAsk from './GistAsk.svelte';
  import { closeSide, openSideChat, sidesOf } from './side.svelte';
  import { sidePane } from './pane.svelte';
  import { WSD } from './words-side';
  import { WS29 } from './words-r29-side';
  import SideRecent from './SideRecent.svelte';
  import './side.css';

  let { id }: { id: string } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  $effect(() => {
    if (app.has('side-chats')) sides.load(id);
  });
  const side = $derived(sidePane.owner === id ? sides.shell(sidePane.side) : undefined);
  const opinion = $derived(side?.sideOf?.kind === 'opinion');
  const helper = $derived(side?.sideOf?.kind === 'helper');
  const title = $derived(helper && side ? side.title : opinion && side ? WSD.opinionTitle(app.agentName(side.agentId)) : WSD.sideChat);
  $effect(() => () => {
    if (sidePane.owner === id) closeSide();
  });
</script>

{#if side}
  <div class="sdpg" role="dialog" aria-modal="true" aria-label={title}>
    <div class="pnav sdpn">
      <div class="rowx">
        <button class="rb k" aria-label={WP.back} onclick={closeSide}><Icon name="chevron-left" size={19} /></button>
        <span class="ttl"><h1 class="ell">{title}</h1><small class="ell bidi">{WSD.about(app.shells.get(id)?.title || W.untitled)}</small></span>
        {#if !opinion && !helper && side && app.has('side-chats-kept')}
          <!-- R29 (138): the clock lists the thread's side chats; a new one leaves this one there. -->
          <SideRecent owner={id} current={side.id} cls="rb k" size={18} />
          <button class="rb k" aria-label={WS29.newChat} onclick={() => openSideChat(app, id, true)}><Icon name="plus" size={18} /></button>
        {:else if !opinion && !helper}<button class="rb k" aria-label={WSD.startOver} onclick={() => openSideChat(app, id, true)}><Icon name="rotate-ccw" size={18} /></button>{/if}
      </div>
    </div>
    {#key side.id}<SideConvo owner={id} {side} touch />{/key}
  </div>
{/if}
{#if sidePane.owner === id && sidePane.side && !side}
  {@const sid = sidePane.side}
  {#key sid}{#await import('./SideLoading.svelte') then pending}<pending.default id={sid} touch={true} />{/await}{/key}
{/if}
{#if sidePane.gist === id}<GistAsk {id} />{/if}
