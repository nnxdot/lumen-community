<script lang="ts">
  // The second opinions on one reply (THREAD-28), under it: a card each, with who gave it, its verdict and the start of
  // what it found while it is short, Read it all (the side chat's place) and Remove. Nothing when there are none.
  import { useApp } from '../../state/context';
  import { sidesOf } from './side.svelte';
  import OpinionCard from './OpinionCard.svelte';

  let { id, entryId }: { id: string; entryId: string } = $props();
  const app = useApp();
  const ops = $derived(app.has('second-opinion') ? sidesOf(app).opinionsOf(id, entryId) : []);
</script>

{#each ops as o (o.id)}<OpinionCard owner={id} side={o} />{/each}
