<script lang="ts">
  // Round 16, lane ghlinks: a GitHub link's page in a window of its own (Open in a new window, or a link opened away
  // from a thread): the page as the pane draws it, filling the window, with the system's own title bar on a Mac and
  // the window's keys on Windows and Linux. Links inside go on here; Back returns through them. Toasts at its foot.
  import { onMount, type Component } from 'svelte';
  import type { App } from '../../state/app.svelte';
  import { provideApp } from '../../state/context';
  import Toast from '../Toast.svelte';
  import { installShell } from '../../shell';
  import { windowKeysShown } from '../../shell/window.svelte';
  import { installTips } from '../../ui/tips';
  import { installContext } from '../../context/open.svelte';
  import { CtxMenu } from '../../state/lazy.svelte';
  import { getShell } from '../../shell/index';
  import { accentFromShell } from '../../accent';
  import { themeFromShell } from '../../theme';
  import { effectsFromShell, startEffects } from '../../effects.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { gho } from './gh-links.svelte';
  import { readGh } from './gh-ref';
  import { ghWindowHref, ghTitle } from './gh-open';
  import { installGitLinks } from './link-click';
  import { WGL } from './words-ghlinks';
  import GhView from './GhView.svelte';

  let { app, id }: { app: App; kind: string; id: string } = $props();
  // svelte-ignore state_referenced_locally
  provideApp(app);
  startEffects();
  // svelte-ignore state_referenced_locally
  app.setLayout('computer');
  // svelte-ignore state_referenced_locally
  (window as unknown as { __lumen: unknown }).__lumen = { app, own: 'gh' };
  // svelte-ignore state_referenced_locally
  const href = ghWindowHref(id);
  const at = href ? readGh(href) : null;
  gho.win = at ? [at] : null;
  // svelte-ignore state_referenced_locally
  const keysHere = windowKeysShown(app.os);
  let WindowKeys = $state.raw<Component | null>(null);
  if (keysHere) void import('../../window/WindowKeys.svelte').then((m) => (WindowKeys = m.default));
  const now = $derived(gho.win?.at(-1));
  $effect(() => {
    document.title = now ? `${ghTitle(now)} · ${WGL.github}` : WGL.github;
  });
  onMount(() => {
    const offTips = installTips();
    const offShell = installShell(app.os);
    const offLinks = installGitLinks(app);
    const offCtx = installContext();
    void getShell(new URLSearchParams(location.search)).then((sh) => {
      void accentFromShell(sh);
      void themeFromShell(sh);
      void effectsFromShell(sh);
    });
    void app.connect();
    return () => {
      offTips();
      offShell();
      offLinks();
      offCtx();
      app.dispose();
    };
  });
</script>

<div class="ownw ghown" data-os={app.os} class:wkeys-on={keysHere}>
  {#if !at}
    <div class="ownwgone"><Icon name="circle-alert" size={18} /><b>{WGL.cantSee(app.machineName)}</b></div>
  {:else if app.status === 'open'}
    <GhView mode="win" />
  {/if}
  {#if WindowKeys}<WindowKeys />{/if}
  {#if CtxMenu.c}<CtxMenu.c />{/if}
  <Toast />
</div>
