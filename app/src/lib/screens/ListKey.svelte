<script lang="ts">
  // Round 11 (lane r11-bar): at the left of the thread's bar on a computer, hides and shows the thread list, so only the
  // thread is on screen (Ctrl B or Ctrl \, ⌘B or ⌘\ on a Mac). Quiet: an icon key with no outline.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { listShown, toggleList, WLS } from './list-side.svelte';
  import { withMod } from '../platform';

  const app = useApp();
  const shown = $derived(listShown());
  const word = $derived(shown ? WLS.hide : WLS.show);
</script>

<button class="ib k lskey" aria-label={word} data-tip="{word}|{withMod(app.os, 'B')}" onclick={() => toggleList(app)}><Icon name="panel-left" /></button>
