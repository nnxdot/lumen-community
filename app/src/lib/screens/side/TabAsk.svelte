<script lang="ts">
  // Round 28 (item 108): Rename's and Delete's dialogs, asked for from a Side by Side tab's menu, drawn in that
  // column's App (as the column's head drew them before it went into the tab).
  import type { App } from '../../state/app.svelte';
  import { provideApp } from '../../state/context';
  import { W } from '../../words';
  import { tabAsk } from './split-cols.svelte';

  let { col, id, what }: { col: App; id: string; what: 'rename' | 'del' } = $props();
  // svelte-ignore state_referenced_locally
  provideApp(col);
  // svelte-ignore state_referenced_locally
  const app = col;
  const s = $derived(app.shells.get(id));
</script>

{#if what === 'rename'}
  {#await import('../Prompt.svelte') then m}<m.default title={W.renameThread} value={s?.title ?? ''} onDone={(v) => { tabAsk.rename = null; if (v !== null) void app.rename(id, v); }} />{/await}
{:else}
  {#await import('../DeleteDialog.svelte') then m}<m.default onDone={(yes) => { tabAsk.del = null; if (yes) void app.remove(id); }} />{/await}
{/if}
