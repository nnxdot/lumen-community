<script lang="ts">
  // The side chat beside its thread on a computer (THREAD-29, PANELS-52): a pane at the detail's right, as the Preview
  // pane is, with the thread list stepping aside while it shows (side.css). Its bar says what it is and about which
  // thread, with Start over, a window of its own and Close. A second opinion opened in full shows here too.
  import type * as P from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { W } from '../../words';
  import { dragRegion } from '../../shell/window.svelte';
  import SideConvo from './SideConvo.svelte';
  import { canOwnWindow, closeSide, openOwnWindow, openSideChat } from './side.svelte';
  import { WSD } from './words-side';
  import { WS29 } from './words-r29-side';
  import SideRecent from './SideRecent.svelte';
  import './side.css';

  let { owner, side, whole = false }: { owner: string; side: P.ThreadShell; whole?: boolean } = $props();
  const app = useApp();
  const opinion = $derived(side.sideOf?.kind === 'opinion');
  // r19-spawn: a helper the thread's agent started reads as its agent and job.
  const helper = $derived(side.sideOf?.kind === 'helper');
  const title = $derived(helper ? side.title : opinion ? WSD.opinionTitle(app.agentName(side.agentId)) : WSD.sideChat);
  const about = $derived(WSD.about(app.shells.get(owner)?.title || W.untitled));
  // R29 (138): side chats are kept: a clock lists them, and a new one leaves this one there.
  const kept = $derived(app.has('side-chats-kept'));
  let pane = $state<HTMLElement>();
  const key = $derived('lumen.side.width.' + (helper ? 'helper' : 'chat'));
  let desired = $state(400);
  let room = $state(800);
  const max = $derived(Math.max(320, Math.floor(room - 280)));
  const clamp = (value: number) => Math.min(max, Math.max(320, Math.round(value)));
  const width = $derived(clamp(desired));
  let drag: { id: number; x: number; width: number } | undefined;
  $effect(() => {
    const parent = pane?.parentElement;
    if (whole || !parent) return;
    const storage = key;
    try {
      const saved = Number(localStorage.getItem(storage));
      desired = Number.isFinite(saved) && saved >= 320 ? saved : 400;
    } catch { desired = 400; }
    room = parent.clientWidth;
    const observer = new ResizeObserver(() => { room = parent.clientWidth; });
    observer.observe(parent, {box:'border-box'});
    return () => { observer.disconnect(); drag = undefined; };
  });
  $effect(() => {
    const parent = pane?.parentElement;
    if (whole || !parent) return;
    parent.style.setProperty('--sdw', width + 'px');
    return () => parent.style.removeProperty('--sdw');
  });
  function remember(value:number) {
    desired = clamp(value);
    try { localStorage.setItem(key,String(desired)); } catch { /* usable for this session */ }
  }
  function start(e: PointerEvent) {
    if (drag || e.button !== 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    drag = {id:e.pointerId, x:e.clientX, width};
    e.preventDefault();
  }
  function move(e: PointerEvent) {
    if (drag?.id === e.pointerId) desired = clamp(drag.width + drag.x - e.clientX);
  }
  function end(e: PointerEvent) {
    if (drag?.id !== e.pointerId) return;
    drag = undefined;
    remember(width);
  }
  function resize(e: KeyboardEvent) {
    const step = e.shiftKey ? 64 : 16;
    const delta = e.key === 'ArrowLeft' ? step : e.key === 'ArrowRight' ? -step : 0;
    if (!delta && !['Home','End','Enter'].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    remember(delta ? width + delta : e.key === 'Home' ? 320 : e.key === 'End' ? max : 400);
  }
</script>

<aside class="sdw" bind:this={pane} class:whole aria-label={title}>
  {#if !whole}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="sdgrip" role="separator" tabindex="0" aria-orientation="vertical"
      aria-valuemin={320} aria-valuemax={max} aria-valuenow={width}
      aria-label={helper ? 'Resize helper chat' : 'Resize side chat'} title="Drag to resize · Double-click to reset"
      onpointerdown={start} onpointermove={move} onpointerup={end} onpointercancel={end}
      onlostpointercapture={end} ondblclick={() => remember(400)} onkeydown={resize}></div>
  {/if}
  <div class="sdh" data-tauri-drag-region={whole ? dragRegion : undefined}>
    <span class="sdi"><Icon name={helper ? 'git-fork' : opinion ? 'users' : 'messages-square'} size={15} /></span>
    <span class="sdtt"><b class="ell">{title}</b><small class="ell bidi">{about}</small></span>
    {#if !opinion && !helper}
      {#if kept}
        <SideRecent {owner} current={side.id} />
        <button class="ib k" aria-label={WS29.newChat} data-tip={WS29.newChatTip} onclick={() => openSideChat(app, owner, true)}><Icon name="plus" size={15} /></button>
      {:else}
        <button class="ib k" aria-label={WSD.startOver} data-tip={WSD.startOverTip} onclick={() => openSideChat(app, owner, true)}><Icon name="rotate-ccw" size={15} /></button>
      {/if}
      {#if canOwnWindow(app) && !whole}<button class="ib k" aria-label={WSD.ownWindow} data-tip={WSD.ownWindow} onclick={() => openOwnWindow(app, 'side', owner, `${WSD.sideChat} · ${app.shells.get(owner)?.title || W.untitled}`)}><Icon name="app-window" size={15} /></button>{/if}
    {/if}
    {#if !whole}<button class="ib k" aria-label={WSD.close} data-tip={WSD.close} onclick={closeSide}><Icon name="arrow-right-to-line" /></button>{/if}
  </div>
  {#key side.id}<SideConvo {owner} {side} />{/key}
</aside>
