<script lang="ts">
  // Side by Side on an open Fold (SHELL-11, PANELS-50), where two fit: a thread on each page, each its own App on the
  // one connection (columns.ts) with its own box, its title bar keeping Take it out. Until a second is picked the right
  // page offers one; the rail stays, and a place chosen there, or Back, leaves Side by Side.
  import { useApp } from '../../state/context';
  import SplitAdd from './SplitAdd.svelte';
  import FoldCell from './FoldCell.svelte';
  import FoldTabs from './FoldTabs.svelte';
  import { split } from './split.svelte';
  import './side.css';

  let { page }: { page: 'left' | 'right' } = $props();
  const win = useApp();
  const id = $derived(split.ids[page === 'left' ? 0 : 1]);
  // svelte-ignore state_referenced_locally
  const nav0 = win.nav;
  $effect(() => {
    if (win.nav !== nav0) split.ids = [];
  });
  const out = (x: string) => (split.ids = split.ids.filter((y) => y !== x));
</script>

<!-- R29 (136): the left page carries Side by Side's tabs (FoldTabs), which close it too; the right page's list to add
     one has no bar of its own. -->
{#if page === 'left'}
  <div class="fsl">
    <FoldTabs />
    {#if id}{#key id}<FoldCell {id} onOut={() => out(id)} />{/key}{/if}
  </div>
{:else if id}
  {#key id}<FoldCell {id} onOut={() => out(id)} />{/key}
{:else}
  <div class="fsadd">
    <SplitAdd />
  </div>
{/if}
