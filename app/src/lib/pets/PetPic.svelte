<script lang="ts">
  // Round 24, lane pets: a pet drawn still, at one mood (the settings' tiles, the import and draw sheets' previews).
  import { runs } from './render';
  import { builtInGrid, isBuiltIn, MOODS, PETS, type Mood } from './sprites';
  import type { PetFile } from './format';
  import './pets.css';

  let { pet, mood = 'ask', size = 40 }: { pet: string | PetFile; mood?: Mood; size?: number } = $props();
  const file = $derived(typeof pet === 'string' ? undefined : pet);
  const grid = $derived(typeof pet === 'string' ? (isBuiltIn(pet) ? builtInGrid(pet, mood) : undefined) : pet.moods?.[mood]);
  const pal = $derived(typeof pet === 'string' ? (isBuiltIn(pet) ? PETS[pet].pal : undefined) : pet.palette);
  const row = $derived(MOODS.indexOf(mood));
</script>

<span class="petpic" style:--pet-a={pal?.a} style:--pet-s={pal?.s} style:--pet-c={pal?.c} style:width="{Math.round(size * 1.2)}px" style:height="{size}px" aria-hidden="true">
  {#if grid}
    <svg viewBox="0 0 12 10" shape-rendering="crispEdges">{#each runs(grid) as r (r.x + ',' + r.y)}<rect x={r.x} y={r.y} width={r.w} height="1" class={r.cls} />{/each}</svg>
  {:else if file?.sheet}
    <span class="cps" style:--row={row} style:--cols={Math.max(...file.sheet.frames)}><span class="cpss" style:background-image="url({file.sheet.png})"></span></span>
  {/if}
</span>
