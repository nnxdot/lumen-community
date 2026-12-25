<script lang="ts">
  // The call made small on a computer: at the foot of the sidebar, above the usage card, taking its own room so
  // nothing in the sidebar is covered (one line in Sidebar.svelte).
  import { useApp } from '../state/context';
  import { bots } from '../bots/bots.svelte';
  import { call } from './call.svelte';
  import CallBar from './CallBar.svelte';

  const app = useApp();
  const bot = $derived(call.bot ? bots(app).find(call.bot) : undefined);
</script>

{#if call.on && call.small && bot}<CallBar {bot} />{/if}
