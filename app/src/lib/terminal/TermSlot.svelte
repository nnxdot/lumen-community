<script lang="ts">
  // Where a thread's terminal goes on a computer, below the conversation. Nothing of the terminal loads, and nothing
  // runs, until it is shown in a thread whose engine has terminals.
  import type { Component } from 'svelte';
  import { useApp } from '../state/context';
  import { paneOpen } from './pane.svelte';
  import { loadPane } from './load';
  import { paneMotion } from '../screens/bar/pane-motion.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const show = $derived(app.has('terminal') && paneOpen(id));
  let C = $state.raw<Component<{ id: string }> | null>(null);
  // Round 27 (item 83): it rises in and goes down again rather than appearing at once (bar/pane-motion.svelte.ts).
  const m = paneMotion(() => id, 'foot', () => show);
  $effect(() => {
    if (show && !C) void loadPane().then((c) => (C = c));
  });
</script>

{#if m.live && C}
  {#key id}<C {id} />{/key}
{/if}
