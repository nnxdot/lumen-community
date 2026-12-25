<script lang="ts">
  // Round 16, lane ghlinks: a GitHub link opened on a phone, or on a Fold's right page: a page of its own over what is
  // there, Back to return. Nothing of it loads until a link is opened.
  import type { Component } from 'svelte';
  import { gho } from './gh-links.svelte';

  let C = $state.raw<Component<{ mode: 'page' }> | null>(null);
  $effect(() => {
    if (gho.page && !C) void import('./GhView.svelte').then((m) => (C = m.default as never));
  });
</script>

{#if gho.page && C}
  <div class="ghpage"><C mode="page" /></div>
{/if}
