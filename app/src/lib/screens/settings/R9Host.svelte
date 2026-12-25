<script lang="ts">
  // Where What's New (SHELL-42), Licences (SHELL-43) and Snake (SHELL-44) draw, wherever they were asked from: mounted
  // once on the page's body by start-r9.svelte.ts with the app. Each part loads the first time it is asked for.
  import type { Component } from 'svelte';
  import type { App } from '../../state/app.svelte';
  import { provideApp } from '../../state/context';
  import { r9 } from './r9-state.svelte';

  let { app }: { app: App } = $props();
  // svelte-ignore state_referenced_locally
  provideApp(app);
  let News = $state.raw<Component | null>(null);
  let Lic = $state.raw<Component | null>(null);
  let Game = $state.raw<Component | null>(null);
  $effect(() => {
    if (r9.whatsNew && !News) void import('./WhatsNew.svelte').then((m) => (News = m.default));
    if (r9.licences && !Lic) void import('./Licences.svelte').then((m) => (Lic = m.default));
    if (r9.snake && !Game) void import('./Snake.svelte').then((m) => (Game = m.default));
  });
</script>

{#if r9.whatsNew && News}<News />{/if}
{#if r9.licences && Lic}<Lic />{/if}
{#if r9.snake && Game}<Game />{/if}
