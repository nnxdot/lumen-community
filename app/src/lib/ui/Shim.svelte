<script lang="ts">
  // The working words' shimmer (POLISH.md 77; under Effects: Full only): a light of the accent passing along the
  // words every 2.2 s. Round 23 (lane motion): it was a gradient clipped to the text and moved by background-position,
  // which the compositor can't move, so the page restyled and repainted the words on every frame while anything
  // worked. Now the words are drawn as they are, and over them, only under Full, a copy in the light's colour seen
  // through a soft window: the window slides one way and the copy inside it slides back by as much, so the copy stays
  // on the words and only the light travels (styles/effects.css, `.shq`). Two `transform` animations started together,
  // run by the compositor; nothing per frame on the page's thread at rest. The window's soft edges are a mask on a
  // still box inside it (`.shm`), so nothing that moves carries a mask. The copy is drawn from an attribute (`::before`),
  // so the words are in the page once (copying, reading them, a screen reader).
  //   <Shim text={words} cls="ww ell" />
  import { effects } from '../effects.svelte';
  import { watchSeen } from './beam-budget.svelte';

  let { text, cls = '' }: { text: string; cls?: string } = $props();
  const seen = (el: HTMLElement) => ({ destroy: watchSeen(el) });
  const lit = $derived(effects.now === 'full');
</script>

<span class="shim {cls}" class:lit use:seen>{text}{#if lit}<span class="shq" aria-hidden="true"><span class="shw"><span class="shm"><span class="sht" data-t={text}></span></span></span></span>{/if}</span>
