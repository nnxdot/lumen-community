<script lang="ts">
  // The window's keys at the top right of the detail column's bar, on Windows and Linux only (shell/window.svelte.ts says where), loaded only there:
  // minimize, maximize or restore, close. Drawn as the bars' icon buttons, wider so they are easy to hit, and reaching
  // the whole bar's height to a press. They come last in the page's order, after the app's own controls, and are
  // never a drag region.
  import { onMount } from 'svelte';
  import { windowControl as w } from './control.svelte';
  import { WW } from '../words-window';
  import './r17-winkeys.css';

  onMount(() => w.watch());
  const max = $derived(w.maximized ? WW.restore : WW.maximize);
</script>

<style>
  .wg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
    shape-rendering: crispEdges;
    flex: none;
  }
  .wg[data-g='close'] {
    shape-rendering: geometricPrecision;
  }
</style>

<div class="wkeys" role="group" aria-label={WW.window} data-tauri-drag-region="false">
  <!-- Round 17 (lane compose, Sam's 24): the window's own glyphs, drawn here in 1-px lines on a 10-px grid as the
       systems draw theirs (a line; a square, or two overlapping when maximized, to restore; a cross), never the icon
       set's (whose square was a filled block and whose minus and cross sat in discs). -->
  <button class="ib k winkey" aria-label={WW.minimize} data-tip={WW.minimize} onclick={() => w.press('minimize')}>
    <svg class="wg" data-g="minimize" viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0 5.5h10" /></svg>
  </button>
  <button class="ib k winkey" aria-label={max} data-tip={max} onclick={() => w.press('maximize')}>
    {#if w.maximized}
      <svg class="wg" data-g="restore" viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0.5 2.5h7v7h-7z M2.5 2.5v-2h7v7h-2" /></svg>
    {:else}
      <svg class="wg" data-g="maximize" viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0.5 0.5h9v9h-9z" /></svg>
    {/if}
  </button>
  <button class="ib k winkey close" aria-label={WW.close} data-tip={WW.close} onclick={() => w.press('close')}>
    <svg class="wg" data-g="close" viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M0.5 0.5l9 9M9.5 0.5l-9 9" /></svg>
  </button>
</div>
