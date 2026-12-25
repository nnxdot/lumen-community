<script lang="ts">
  // Round 10 (lane r10-list): the list's title row, on every place of a computer: 46 px, the window's drag region
  // wherever there is no control. On a Mac the window's three buttons sit at its left (the --inset-left the shell
  // gives); on Windows and Linux the row starts at the left edge (the window's own keys are at the far right of the
  // thread's bar). The place strip, then Search and commands and New thread at its right, always at the same place.
  import './places.css';
  import { dragRegion } from '../shell/window.svelte';
  import { useApp } from '../state/context';
  import { CommandMenu } from '../state/lazy.svelte';
  import { menuTyped } from '../state/menuTyped.svelte';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { withMod } from '../platform';
  import Strip from './Strip.svelte';
  import { newHere } from './new-here';

  // Round 13: a place whose + makes something else (Bots: New bot) says so and does it; Ctrl N stays New thread.
  let { newLabel, onnew }: { newLabel?: string; onnew?: () => void } = $props();
  const app = useApp();
  const searchTip = $derived(`${W.search}|${withMod(app.os, 'K')}|${withMod(app.os, 'T')}`);
  function search() {
    void CommandMenu.get();
    menuTyped.text = '';
    app.menu = true;
  }
</script>

<div class="lh pl-title" data-tauri-drag-region={dragRegion}>
  <Strip />
  <span class="pl-sp" data-tauri-drag-region={dragRegion}></span>
  <button class="ib k pl-search" aria-label={W.search} data-tip={searchTip} onclick={search}><Icon name="search" size={16} /></button>
  {#if !app.guest}
  <button class="pl-new k" aria-label={newLabel ?? W.newThread} data-tip={newLabel ?? `${W.newThread}|${withMod(app.os, 'N')}`} onclick={() => (onnew ? onnew() : void newHere(app))}
    ><!-- Round 17 (lane compose, Sam's 17): its own + in two 1.75-px strokes, never the icon set's (Solar's is a disc,
    so the key drew a disc in a disc) --><svg class="pl-plus" viewBox="0 0 14 14" width="14" height="14" aria-hidden="true"><path d="M7 1.5v11M1.5 7h11" /></svg></button>
  {/if}
</div>
