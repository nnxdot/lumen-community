<script lang="ts">
  // Round 27 (lane lists, Sam's 74): the Group choice in the phone's and the Fold's filter sheet (phone/Sheets.svelte
  // mounts it under the computers), the same groups and switches as the computer's Group key, each place its own. A
  // way of grouping is chosen and the sheet closes (`after`); a switch turns where it is and the sheet stays.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WR27L } from '../words-r27-lists';
  import { grouping, placeOf, setGrouping } from './grouping.svelte';
  import { BY_ICON } from './grouping';
  import { herOrder, setHerOrder } from './order.svelte';
  import './grouping.css';

  let { after }: { after: (f: () => void) => void } = $props();
  const app = useApp();
  const place = $derived(placeOf(app.nav === 'machines' ? '' : app.nav));
  const c = $derived(place ? grouping[place] : null);
  // Round 27 (Sam's 96): once she has dragged a thread, the way back to the usual order.
  const hers = $derived(!!place && !!herOrder(app, place));
</script>

{#if place && c}
  <h6 class="sgh">{WR27L.groupBy}</h6>
  <div role="radiogroup" aria-label={WR27L.groupBy}>
    {#each BY_ICON as [v, icon] (v)}
      <button class="mrow k" role="radio" aria-checked={c.by === v} data-by={v} onclick={() => after(() => setGrouping(place, { by: v }))}><Icon name={icon} size={18} /><span class="ell">{WR27L.by[v]}</span>{#if c.by === v}<Icon name="check" size={15} class="tick" />{/if}</button>
    {/each}
  </div>
  <button class="mrow k" role="switch" aria-checked={c.helpers} data-sw="helpers" onclick={() => setGrouping(place, { helpers: !c.helpers })}><Icon name="git-fork" size={18} /><span class="ell">{WR27L.helpers}</span>{#if c.helpers}<Icon name="check" size={15} class="tick" />{/if}</button>
  <button class="mrow k" role="switch" aria-checked={c.waiting} data-sw="waiting" onclick={() => setGrouping(place, { waiting: !c.waiting })}><Icon name="hourglass" size={18} /><span class="ell">{WR27L.waiting}</span>{#if c.waiting}<Icon name="check" size={15} class="tick" />{/if}</button>
  {#if hers}<button class="mrow k" data-usual onclick={() => after(() => void setHerOrder(app, place, null))}><Icon name="rotate-ccw" size={18} /><span class="ell">{WR27L.usual}</span></button>{/if}
{/if}
