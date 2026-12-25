<script lang="ts">
  // Round 19 (addons-phone): what add-ons put over a phone's page and the Fold's right page: an add-on's pane as a
  // page, and the share sheet. One line in PhoneApp.svelte and FoldApp.svelte; nothing of it loads until one opens.
  import type { Component } from 'svelte';
  import { useApp } from '../state/context';
  import { pane } from './pane.svelte';
  import { shared } from './share.svelte';
  import { demoOn, watchAddons } from './source.svelte';
  import { openAddonPane } from './pane.svelte';
  import { openShare } from './share.svelte';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  // The checker's and the design pass's way in, with the MockEngine's add-on scenes only (`?addons=…`).
  if (demoOn()) {
    watchAddons(app);
    (window as unknown as { __lumenAddonsDemo?: unknown }).__lumenAddonsDemo = {
      share: (text: string, subject = '') => openShare(app, async () => ({ text, subject })),
      pane: (addonId: string, partId: string) => openAddonPane({ addonId, partId }),
    };
  }
  let Page = $state.raw<Component<{ fold?: boolean }> | null>(null);
  let Share = $state.raw<Component<{ fold?: boolean }> | null>(null);
  $effect(() => {
    if (pane.at && !Page) void import('./AddonPage.svelte').then((m) => (Page = m.default as never));
    if (shared.open && !Share) {
      watchAddons(app);
      void import('./ShareSheet.svelte').then((m) => (Share = m.default as never));
    }
  });
</script>

{#if pane.at && Page}<Page {fold} />{/if}
{#if shared.open && Share}<Share {fold} />{/if}
