<script lang="ts">
  // Round 26, lane boat (drawing 5-boat, "2."): the bottom bar's key for boat, beside the machines key: the mark, with
  // the count of running sandboxes beside it (round 27, Sam's 63: a figure, as the drawing 3-foot-updates, no badge on
  // its corner). It opens the pop-up of every sandbox (BoatPop, loaded when first opened). On the open Fold and a
  // tablet (`fold`) it opens the same list as a sheet. Nothing while the add-on is off.
  import type { Component } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { boatOf } from './store.svelte';
  import { WB } from '../words-r26-boat';
  import { WR27U } from '../words-r27-updates';
  import './boat.css';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  const st = boatOf(app);
  $effect(() => st.hold());
  const n = $derived(st.running.length);
  let key: HTMLButtonElement | undefined = $state();
  let open = $state(false);
  let Pop = $state.raw<Component<{ anchor: HTMLElement; onClose: () => void }> | null>(null);
  let Sheet = $state.raw<Component<{ onClose: () => void }> | null>(null);
  async function toggle() {
    if (open) return void (open = false);
    if (fold) Sheet ??= (await import('./BoatSheet.svelte')).default;
    else Pop ??= (await import('./BoatPop.svelte')).default;
    open = true;
  }
</script>

{#if st.shown}
  <button class="bt-key k" class:on={open} bind:this={key} aria-label="{WB.key}: {WB.keyTip(n)}" data-tip={open ? undefined : WB.keyTip(n)} aria-haspopup="dialog" aria-expanded={open} onclick={toggle}>
    <span class="bt-ki"><Icon name="boat" size={fold ? 19 : 16} /></span>{#if n}<b class="bt-n">{WR27U.boatCount(n)}</b>{/if}
  </button>
  {#if open && Pop && key && !fold}<Pop anchor={key} onClose={() => (open = false)} />{/if}
  {#if open && Sheet && fold}<Sheet onClose={() => (open = false)} />{/if}
{/if}
