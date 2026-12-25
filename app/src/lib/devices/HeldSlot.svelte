<script lang="ts">
  // PROTOCOL.md "A held engine" on a computer: the sidebar's place for the notice that this computer's engine holds
  // one of its files. Only this is in the first script; the notice and its words load when there is one.
  import { useApp } from '../state/context';

  const app = useApp();
</script>

{#if app.info?.held?.length}{#await import('./HeldLine.svelte') then M}<M.default />{/await}{/if}
