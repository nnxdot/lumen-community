<script lang="ts">
  // Round 10 (lane r10-list; locked-2026-11-26/locked-dark.png): the places as icons in the list's title row. The
  // place on screen is a pill with its icon, name and count; the others are 28 px icon keys with a small count badge
  // where the place has one. A tab list for a screen reader and the keyboard: one stop for Tab, the arrow keys (and
  // Home, End) move along it, Enter or Space chooses. Each tooltip says the name, what the count means and the key.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Count from '../ui/Count.svelte';
  import { cap } from '../words';
  import { withMod } from '../platform';
  import { goTo, placeKey, placeNow, placesOf, type PlaceId } from './places';
  import { WPL } from './words-places';

  const app = useApp();
  const list = $derived(placesOf(app));
  const now = $derived(placeNow(app));
  // The key Tab stops on: the place on screen, or the one the arrows last moved to.
  let at = $state<PlaceId | null>(null);
  const stop = $derived(at && list.some((p) => p.id === at) ? at : now);
  let box: HTMLDivElement | undefined = $state();

  function key(e: KeyboardEvent) {
    const i = list.findIndex((p) => p.id === stop);
    let j = -1;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') j = (i + 1) % list.length;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') j = (i - 1 + list.length) % list.length;
    else if (e.key === 'Home') j = 0;
    else if (e.key === 'End') j = list.length - 1;
    if (j < 0) return;
    e.preventDefault();
    e.stopPropagation();
    at = list[j].id;
    queueMicrotask(() => box?.querySelector<HTMLElement>(`[data-place="${list[j].id}"]`)?.focus());
  }
  function choose(id: PlaceId) {
    at = null;
    goTo(app, id);
  }
</script>

<div class="pl-strip" role="tablist" aria-label={WPL.places} tabindex="-1" bind:this={box} onkeydown={key}>
  {#each list as p (p.id)}
    {@const on = p.id === now}
    <button
      class="pl-k k"
      class:on
      role="tab"
      aria-selected={on}
      aria-label={p.n && p.means ? `${p.name}, ${p.means}` : p.name}
      tabindex={p.id === stop ? 0 : -1}
      data-place={p.id}
      data-tip="{p.name}{p.n && p.means ? `: ${p.means}` : ''}|{withMod(app.os, placeKey(p.id))}"
      onclick={() => choose(p.id)}
      onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), e.stopPropagation(), choose(p.id))}
    >
      <Icon name={p.icon} size={14} />
      <span class="pl-n ell">{p.name}</span>
      {#if p.n}<span class="{on ? 'pl-c' : 'pl-b'} {p.tone}" aria-hidden="true"><Count text={cap(p.n)} /></span>{/if}
    </button>
  {/each}
</div>
