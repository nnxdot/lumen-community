<script lang="ts">
  // Round 28 (item 100, her pick B in r28-notes/20-end-strips.html): what was up to three strips at a thread's end, each
  // its own size and shape, is one card above the message box: the agent's limit (LimitLine, with the agent's own words
  // on it, item 118), and the long thread (FreshStrip), in that order, each a row with the
  // same parts in the same places and hairlines between. A row that is done (the limit is gone, the
  // strip put away or used) lifts off and floats away and the rest close the gap; a new one opens into its place
  // (motion.ts). With no row there is no card. Not in New thread's box or a side box (Composer mounts it as it mounted
  // the strip).
  import './endcard.css';
  import LimitLine from '../cards/LimitLine.svelte';
  import FreshStrip from '../compose/FreshStrip.svelte';
  import { hush } from './motion';

  let { id }: { id: string } = $props();
  // A card drawn for another thread (or for the first time) shows its rows at once: only a row that comes or goes
  // while the thread is on screen moves.
  $effect.pre(() => {
    void id;
    hush();
  });
</script>

{#key id}
  <div class="endc">
    <LimitLine {id} />
    <FreshStrip {id} />
  </div>
{/key}
