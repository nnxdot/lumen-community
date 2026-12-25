<script lang="ts">
  // The agent comet (round 14, lane solar, Sam's "do the comet"; lumen-next-drawings/r14-comet/): a 3 px ring round
  // what it sits in (a row's circle, a list picture, a bot's face), a conic gradient from nothing (0 to 45%) to the
  // agent's colour, turning once every 1.2 s while the agent writes. Under reduced motion or Effects: Off, off screen,
  // while the page is hidden or a pop-up covers the app, it is a still quarter arc (styles/comet.css). Only `transform`
  // moves, so the compositor turns it and nothing runs while nothing works.
  //   <Comet live={working} colour={cometColour(agentId)} />   in a positioned box; `radius` for a rounded square.
  // `out`: the agent has just stopped and the row changes in place (POLISH.md 54): the still arc fades out in 300 ms.
  // Round 26 (lane look, item 42): `wkg` is its theme hook; a theme's `work.glow` gives its colour, thickness, speed and
  // shape (theme/work.ts, styles/comet.css).
  import { effects } from '../effects.svelte';
  import { watchSeen } from './beam-budget.svelte';

  let { live = false, colour = 'var(--color-ag-other)', radius, out = false }: { live?: boolean; colour?: string; radius?: string; out?: boolean } = $props();
  const run = $derived(live && effects.moves);
  const seen = (el: HTMLElement) => ({ destroy: watchSeen(el) });
</script>

<span class="comet wkg" class:run class:out style:--cm={colour} style:border-radius={radius} use:seen aria-hidden="true" data-comet={run ? 'run' : 'still'}><span class="cmf"></span></span>
