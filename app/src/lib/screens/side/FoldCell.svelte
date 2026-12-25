<script lang="ts">
  // One page of Side by Side on a Fold: the thread's page (PThread) on an App of its own, drawn as the right page draws
  // a thread alone. Round 13 (Sam's 11): the same bar (its title, what the agent does, More), the same page and box on
  // either page; More is the window's sheet for this thread (columns.ts), with Take it out among its rows. A page that
  // throws while it draws, or whose thread never comes, shows PaneFailed in its place (Sam's 17).
  import { onDestroy } from 'svelte';
  import { useApp, provideApp } from '../../state/context';
  import PThread from '../../phone/PThread.svelte';
  import { columnApp, endColumn } from './columns';
  import { markColumn } from './split.svelte';
  import PaneFailed, { noteFailed } from './PaneFailed.svelte';
  import { paneLate } from './pane-late.svelte';

  let { id, onOut }: { id: string; onOut: () => void } = $props();
  const win = useApp();
  // svelte-ignore state_referenced_locally
  const col = columnApp(win, id, 'fold');
  provideApp(col);
  markColumn();
  onDestroy(() => endColumn(col));
  // svelte-ignore state_referenced_locally
  const late = paneLate(col, id);
</script>

<div class="fsc">
  {#if late.now}
    <PaneFailed onClose={onOut} />
  {:else if col.detail?.loaded || col.shells.has(id)}
    <svelte:boundary onerror={noteFailed}>
      <PThread {id} fold />
      {#snippet failed()}<PaneFailed onClose={onOut} />{/snippet}
    </svelte:boundary>
  {/if}
</div>
