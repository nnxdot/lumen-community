<script lang="ts">
  import { installSounds } from '../../notify/sounds.svelte';
  // A thread, or its side chat, in a window of its own (THREAD-47, SHELL-10, PANELS-51, PLATFORM-09): the thread's
  // whole screen (its bar with its More menu, the conversation and its message box), or the side chat as its pane
  // shows it, filling the window. The window keeps the system's own title bar. Toasts show at its foot.
  import { onMount } from 'svelte';
  import type { App } from '../../state/app.svelte';
  import { provideApp } from '../../state/context';
  import { ThreadPane } from '../../state/lazy.svelte';
  import type { Component } from 'svelte';
  import Detail from '../Detail.svelte';
  import Toast from '../Toast.svelte';
  import { installKeys } from '../../keys';
  import { installShell } from '../../shell';
  import { windowKeysShown } from '../../shell/window.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { installTips } from '../../ui/tips';
  import { installGitLinks } from '../git/link-click';
  import { getShell } from '../../shell/index';
  import { accentFromShell } from '../../accent';
  import { themeFromShell } from '../../theme';
  import { effectsFromShell, startEffects } from '../../effects.svelte';
  import { W } from '../../words';
  import SidePane from './SidePane.svelte';
  import { openSideChat, sidesOf } from './side.svelte';
  import { sidePane } from './pane.svelte';
  import { markColumn } from './split.svelte';
  import { WSD } from './words-side';
  import './side.css';

  let { app, kind, id }: { app: App; kind: 'thread' | 'side'; id: string } = $props();
  // svelte-ignore state_referenced_locally
  provideApp(app);
  // A window of its own has no Side by Side and no side chat pane of its own: it is one thing.
  markColumn();
  startEffects();
  // svelte-ignore state_referenced_locally
  app.setLayout('computer');
  // svelte-ignore state_referenced_locally
  app.sel = id;
  // svelte-ignore state_referenced_locally
  app.view = 'thread';
  // svelte-ignore state_referenced_locally
  (window as unknown as { __lumen: unknown }).__lumen = { app, own: kind };
  // One thread: the keys act on it (A, D, E, R, Esc, Go to File), but nothing moves the selection to another.
  // svelte-ignore state_referenced_locally
  app.move = () => {};
  // Windows and Linux: the window's own keys, as the main window's detail has them (the side chat's bar draws them here).
  // svelte-ignore state_referenced_locally
  const keysHere = kind === 'side' && windowKeysShown(app.os);
  let WindowKeys = $state.raw<Component | null>(null);
  if (keysHere) void import('../../window/WindowKeys.svelte').then((m) => (WindowKeys = m.default));
  void ThreadPane.get();
  // svelte-ignore state_referenced_locally
  const sides = sidesOf(app);
  const s = $derived(app.shells.get(id));
  const gone = $derived(app.status === 'open' && !!app.info && !s);
  // R29 (138): the side chat picked from the clock, else the newest.
  const picked = $derived(kind === 'side' && sidePane.owner === id ? sides.shell(sidePane.side) : undefined);
  const chat = $derived(kind === 'side' ? (picked?.sideOf?.kind === 'chat' ? picked : sides.chatOf(id)) : undefined);
  let asked = false;
  $effect(() => {
    if (kind !== 'side' || !app.info) return;
    sides.load(id);
    if (!chat && !asked && sides.byOwner.has(id)) {
      asked = true;
      void openSideChat(app, id);
    }
  });
  $effect(() => {
    document.title = kind === 'side' ? `${WSD.sideChat} · ${s?.title || W.untitled}` : s?.title || W.untitled;
  });
  onMount(() => {
    const offSounds = installSounds(app);
    const offTips = installTips();
    const offShell = installShell(app.os);
    const offKeys = kind === 'thread' ? installKeys(app) : () => {};
    let offLooks = () => {};
    // Round 16 (ghlinks): a GitHub link in this window opens beside its thread here.
    const offGitLinks = installGitLinks(app);
    void getShell(new URLSearchParams(location.search)).then((sh) => {
      void accentFromShell(sh);
      void themeFromShell(sh);
      void effectsFromShell(sh);
      // THEMES.md: a window of its own shows the theme the main window does, and repaints with it.
      void import('../../theme/looks.svelte').then((m) => (offLooks = m.startLooks(app, sh)));
    });
    void app.connect();
    return () => {
      offSounds();
      offTips();
      offShell();
      offKeys();
      offLooks();
      offGitLinks();
      sides.dispose();
      app.dispose();
    };
  });
</script>

<div class="ownw" class:side={kind === 'side'} data-os={app.os}>
  {#if gone}
    <div class="ownwgone"><Icon name="circle-alert" size={18} /><b>{WSD.threadGone}</b></div>
  {:else if kind === 'thread'}
    <Detail />
  {:else if chat}
    <div class="ownside" class:wkeys-on={keysHere}><SidePane owner={id} side={chat} whole />{#if WindowKeys}<WindowKeys />{/if}</div>
  {/if}
  <Toast />
</div>
