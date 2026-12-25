<script lang="ts">
  // Round 19, lane addons-screens (ADDONS.md §8): the add-on panes as rows of a phone's and a Fold's ⋯ sheet: the
  // thread's ⋯ lists every pane that shows here, the list's ⋯ only the global ones. A row opens its pane as a page.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { addonRows } from './panes.svelte';

  let { threadId, onPick }: { threadId: string | null; onPick: () => void } = $props();
  const app = useApp();
  const rows = $derived(addonRows(app, threadId));
</script>

{#each rows as r (r.key)}
  <button class="mrow k" data-addon-row={r.key} onclick={() => { onPick(); r.act(); }}><Icon name={r.icon} size={15} /><span class="ell">{r.title}</span>{#if r.sub}<small class="ell">{' · '}{r.sub}</small>{/if}</button>
{/each}
