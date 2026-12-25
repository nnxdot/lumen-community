<script lang="ts">
  import { useApp } from '../../state/context';
  import { retainedMessage } from './retained';

  let { id, before }: { id: string; before: string } = $props();
  const app = useApp();
  const line = $derived(app.detail?.id === id ? retainedMessage(app.detail.entries, before) : undefined);
</script>

{#if line}
  <p class="retained"><b>Last message kept</b> <span class="bidi">{line}</span></p>
{/if}

<style>
  .retained { color:var(--color-m1); overflow-wrap:anywhere; }
  b { display:block; color:var(--color-tx); }
</style>
