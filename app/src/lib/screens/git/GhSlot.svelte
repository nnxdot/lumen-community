<script lang="ts">
  // Round 16, lane ghlinks: where a GitHub link opened from a thread goes on a computer, beside the thread. One pane at
  // a time beside a thread: opened, it hides Preview, Files and a side chat; any of them opened after closes it.
  // Nothing of the page loads, and nothing runs, until a link is opened here.
  import type { Component } from 'svelte';
  import { untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import { previewShown, showPreview } from '../../preview/pane.svelte';
  import { filesShown, showFiles } from '../files/open.svelte';
  import { sidePane } from '../side/pane.svelte';
  import { closeGhPane, ghPaneShown, ghAside } from './gh-links.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const on = $derived(app.layout === 'computer' && ghPaneShown(id));
  const others = $derived(previewShown(id) || filesShown(id) || sidePane.owner === id);
  // The one opened last wins: a link opened hides the others; one of them opened after closes the link's pane.
  let wasOn = false;
  $effect(() => {
    const g = on,
      o = others;
    untrack(() => {
      if (g && o) {
        if (!wasOn) {
          if (previewShown(id)) showPreview(id, false);
          if (filesShown(id)) showFiles(id, false);
          if (sidePane.owner === id) sidePane.owner = sidePane.side = null;
        } else closeGhPane(id);
        return;
      }
      wasOn = g;
    });
  });
  const show = $derived(on && !others);
  $effect(() => {
    if (!show) return;
    ghAside.on = true;
    return () => {
      ghAside.on = false;
    };
  });
  let C = $state.raw<Component<{ mode: 'pane'; owner: string }> | null>(null);
  $effect(() => {
    if (show && !C) void import('./GhView.svelte').then((m) => (C = m.default as never));
  });
</script>

{#if show && C}
  <C mode="pane" owner={id} />
{/if}
