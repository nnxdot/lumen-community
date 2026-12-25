<script lang="ts">
  // Where a thread's Files panel goes on a computer, beside the thread, in Preview's place: the two are one side
  // pane, and the one opened last shows. Nothing of the panel loads, and nothing runs, until it is shown in a thread
  // whose engine has it.
  import type { Component } from 'svelte';
  import { untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import { previewShown, showPreview } from '../../preview/pane.svelte';
  import { filesShown, fs, loadGoto, loadPane, showFiles } from './open.svelte';
  import { paneMotion } from '../bar/pane-motion.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const on = $derived(app.has('files-panel') && app.layout === 'computer' && filesShown(id));
  const pv = $derived(previewShown(id));
  // The one opened last wins: Files hides Preview as it opens, Preview hides Files.
  let before = false;
  $effect(() => {
    const f = on,
      p = pv;
    untrack(() => {
      if (f && p) {
        if (!before) showPreview(id, false);
        else showFiles(id, false);
      }
      before = f && !p;
    });
  });
  const show = $derived(on && !pv);
  // Round 27 (item 83): it slides in from the edge and out again, and crossfades with Preview (bar/pane-motion.svelte.ts).
  const m = paneMotion(() => id, 'side', () => show);
  let C = $state.raw<Component<{ id: string }> | null>(null);
  // Go to File, for the thread on screen.
  let G = $state.raw<Component<{ id: string }> | null>(null);
  $effect(() => {
    if (fs.goto && !G) void loadGoto().then((c) => (G = c));
  });
  $effect(() => {
    if (show && !C) void loadPane().then((c) => (C = c));
  });
</script>

{#if m.live && C}
  {#key id}<C {id} />{/key}
{/if}
{#if fs.goto && G && app.layout === 'computer'}<G {id} />{/if}
