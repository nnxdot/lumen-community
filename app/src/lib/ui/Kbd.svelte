<script lang="ts">
  // A key as it is shown anywhere in the app (round 10, lane r10-thread, Sam's "soft caps"): a filled cap with no
  // outline, 19 px high, radius 5, the UI face at 11.5 px medium (styles/r10-thread.css, `.kc`, the one place its look is
  // set). Its name follows the computer: ↵ and ⇧ on a Mac, Enter and Shift elsewhere (ui/keycap.ts). Round 10, the
  // join: a phone and the open Fold keep the key hint they had before the round (`.kbd`, with `cap` drawing it as a key,
  // POLISH.md 52), word for word, since their layouts are not changed this round.
  import { useApp } from '../state/context';
  import { capWord, osOfPage } from './keycap';

  let { k, cap = false }: { k: string; cap?: boolean } = $props();
  const app = useApp();
  const touch = $derived(!!app && app.layout !== 'computer');
  const word = $derived(capWord(app?.os ?? osOfPage(), k));
</script>

{#if touch}<span class="kbd" class:cap>{k}</span>{:else}<span class="kc">{word}</span>{/if}
