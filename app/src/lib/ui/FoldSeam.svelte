<script lang="ts">
  // The open Fold's seam (round 14, lane solar, Sam's "do the comet"; lumen-next-drawings/r14-comet/fold-comet.png): a
  // quiet 1 px hairline on the list's ground and, while any agent works, a short comet of the working agent's colour
  // (3 px wide, 110 px long, fading at its tail) falling down it about every 3 s. Nothing moves when none works, under
  // reduced motion or Effects: Off, off screen, while the page is hidden or a pop-up covers the app (styles/comet.css):
  // then it is only its hairline. Only `transform` moves. It took the oil's band.
  import { useApp } from '../state/context';
  import { effects } from '../effects.svelte';
  import { watchSeen } from './beam-budget.svelte';
  import { cometColour } from './comet';

  const app = useApp();
  const live = $derived(app.working > 0);
  // The first thread that works gives the comet its colour (its agent's; a bot's violet).
  const colour = $derived.by(() => {
    if (!live) return undefined;
    for (const s of app.shells.values()) if (s.run === 'working') return cometColour(s.agentId, app.isBot(s.agentId));
    return undefined;
  });
  const run = $derived(live && effects.moves);
  const seen = (el: HTMLElement) => ({ destroy: watchSeen(el) });
</script>

<span class="seam fseam" class:run style:--cm={colour} use:seen aria-hidden="true" data-comet={run ? 'run' : 'still'}><i></i></span>
