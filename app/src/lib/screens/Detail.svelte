<script lang="ts">
  // The detail column: what the selection is, drawn as its conversation, or a review as its changes. Round 10 (lane
  // r10-thread): a request, a question and a failure are the last thing in their thread, so a chosen row shows the
  // thread, scrolled to its end; there is no screen of their own on a computer.
  import { useApp } from '../state/context';
  import { WLB } from './words-labels';
  import { BotsPage, NewPane, ReviewPane, ThreadPane } from '../state/lazy.svelte';
  import ZeroDetail from './ZeroDetail.svelte';
  import DetailHead from './DetailHead.svelte';
  import { afterFirstPaint } from './thread/first-paint';
  import type { Component } from 'svelte';
  import { dragRegion, windowKeysShown } from '../shell/window.svelte';
  import { picked } from '../state/pick.svelte';
  import { split } from './side/split-ids.svelte';
  import Recover from '../recover/Recover.svelte';

  const app = useApp();
  // Windows and Linux: the window's own keys at the top right, with room kept for them in every bar below.
  const keysHere = windowKeysShown(app.os);
  const keys = $derived(keysHere && app.layout === 'computer');
  // Loaded only where they show; the room for them is kept from the first frame.
  let WindowKeys = $state.raw<Component | null>(null);
  $effect(() => {
    if (keys && !WindowKeys) void import('../window/WindowKeys.svelte').then((m) => (WindowKeys = m.default));
  });
  const s = $derived(app.sel ? app.shells.get(app.sel) : undefined);
  const kind = $derived(app.decisionKind());
  // Settings is a pop-up over the app (SettingsDialog): the detail keeps what it shows behind it.
  const what = $derived.by(() => {
    // Round 25 (lane draft): New thread shows where a thread shows.
    if (app.newOpen && app.newThread) return 'new';
    if (app.view === 'bots') return 'bots';
    // Round 9 (SHELL-05): several picked in the Inbox.
    if (picked.size > 1 && app.nav === 'inbox') return 'bulk';
    // Round 28 (lane review, Sam's 111): Review is a page about her repositories where no thread is chosen.
    if (!s && app.nav === 'review' && app.has('review-board')) return 'review-page';
    if (!s) return 'zero';
    if (app.view === 'thread') return 'thread';
    // Round 20 (readyview): a ready thread opens to its conversation or its review, as this device chose.
    if (kind === 'review' && !s.done) return app.readyOpens(s.id) === 'thread' ? 'thread' : 'review';
    return 'thread';
  });
  $effect(() => {
    // At start the thread's pane is not in the first script: its chunk is asked for once the first frame is drawn
    // (first-paint.ts), and meanwhile its bar shows over an empty conversation area. After that, at once.
    if (what === 'thread' && !ThreadPane.c) void afterFirstPaint().then(() => ThreadPane.get());
    if (what === 'review') void ReviewPane.get();
    if (what === 'bots') void BotsPage.get();
    if (what === 'new') void NewPane.get();
  });
</script>

<section class="det" class:wkeys-on={keys} aria-label={WLB.detail}>
  {#if what === 'new'}
    {#if NewPane.c}<Recover name="New thread" fill><NewPane.c /></Recover>{:else}<div class="dh" data-tauri-drag-region={dragRegion}></div>{/if}
  {:else if split.ids.length && app.layout === 'computer' && app.nav !== 'review'}
    {#await import('./side/SplitPane.svelte') then M}<M.default />{/await}
  {:else if what === 'bulk'}
    {#await import('./BulkDetail.svelte') then M}<M.default />{/await}
  {:else if what === 'bots'}
    {#if BotsPage.c}<BotsPage.c part="detail" />{:else}<div class="dh" data-tauri-drag-region={dragRegion}></div>{/if}
  {:else if what === 'review-page'}
    {#await import('./review/ReviewPage.svelte') then M}<Recover name="Review" fill><M.default /></Recover>{/await}
  {:else if what === 'zero' || !s}
    <ZeroDetail />
  {:else if what === 'review' && ReviewPane.c}
    {#key s.id}<Recover name="The review" fill><ReviewPane.c id={s.id} /></Recover>{/key}
  {:else if what === 'thread' && ThreadPane.c}
    {#key s.id}<Recover name="The thread" fill><ThreadPane.c id={s.id} /></Recover>{/key}
  {:else if what === 'thread'}
    <!-- Until the pane's chunk has come (only at start): the real bar, and the conversation's ground, empty. -->
    {#key s.id}<DetailHead id={s.id} /><div class="db conv r10wait"></div>{/key}
  {:else}
    <div class="dh" data-tauri-drag-region={dragRegion}></div>
  {/if}
  {#if keys && WindowKeys}<WindowKeys />{/if}
</section>
