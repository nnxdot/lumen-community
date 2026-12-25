<script lang="ts">
  // Where a thread's preview goes on a computer, beside the thread. Nothing of the pane loads, and nothing runs, until
  // it is shown in a thread whose engine has the Preview pane.
  import type { Component } from 'svelte';
  import { useApp } from '../state/context';
  import { previewShown } from './pane.svelte';
  import { loadPane } from './open.svelte';
  import { paneMotion } from '../screens/bar/pane-motion.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const show = $derived(app.has('preview') && app.layout === 'computer' && previewShown(id));
  let C = $state.raw<Component<{ id: string }> | null>(null);
  // Round 27 (item 83): it slides in from the edge and out again, and crossfades with Files (bar/pane-motion.svelte.ts).
  const m = paneMotion(() => id, 'side', () => show);
  $effect(() => {
    if (show && !C) void loadPane().then((c) => (C = c));
  });
</script>

{#if m.live && C}
  {#key id}<C {id} />{/key}
{/if}
