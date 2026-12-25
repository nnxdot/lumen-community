<script lang="ts">
  // The beam (POLISH.md 70): a soft light that travels round the rounded border of a box while an agent works, in one
  // colour since round 14 (the working agent's, `colour`; styles/effects.css), with a longer
  // faint tail, over a faint still edge, and a soft glow just outside the border. For a request that waits for you
  // (`tone="waiting"`) it is a slow amber pulse instead, a breath of about 2.6 s, not a travelling light.
  //
  //   <Beam active={working}><Composer {id} /></Beam>    round the first element inside not marked data-beam-skip
  //   <Beam size="line" active={live} />                 a line along the lower edge of the positioned box it sits in
  //
  // It costs nothing at rest and almost nothing while it runs: CSS only, a turning square of conic gradient seen
  // through a mask of the border, animated by `transform` alone, so the compositor moves it and the page's own thread
  // paints nothing per frame (no script per frame, no canvas, no timer). It pauses off screen and while the page is
  // hidden (beam.svelte.ts). Under Effects: Off and reduced motion, and under Calm when another effect on the screen
  // leads, it is the still edge in the accent (amber for a request). Where the border mask can't be drawn
  // (no `mask-composite`), it is the still edge too, never a broken box. A line (round 25: a working row's, drawn only
  // where Settings → Appearance → Working threads says "Line under the row", work-mark.svelte.ts) stands in for the
  // comet round the row's picture, so it shows and moves under Calm and Full as the comet does, and is a still line
  // under Off and reduced motion; it is no part of Calm's one-effect budget. Round 26 (lane look, item 42): the line is
  // the theme hook `wkl`, and a theme's `work.line` gives its colour, thickness, speed and shape (theme/work.ts,
  // styles/comet.css).
  // Its size is the class `bm-ring` or `bm-line`, never a bare `ring`: Tailwind's `ring` utility would draw a 1 px
  // outline round a working composer.
  import type { Snippet } from 'svelte';
  import { untrack } from 'svelte';
  import { effects } from '../effects.svelte';
  import { PRIORITY, budget, fit, watchSeen, type BeamSize, type BeamTone } from './beam-budget.svelte';

  // colour: a working beam's one colour (round 14, lane solar: the working agent's, ui/comet.ts); the working teal if none.
  let { active, tone = 'working', size = 'ring', colour, children }: { active: boolean; tone?: BeamTone; size?: BeamSize; colour?: string; children?: Snippet } = $props();

  let host = $state<HTMLElement | null>(null);
  let ring = $state<HTMLElement | null>(null);
  const shown = $derived(active);
  let me = 0;
  $effect(() => {
    const on = shown && size !== 'line';
    const p = size === 'line' ? PRIORITY.line : PRIORITY[tone];
    untrack(() => {
      if (on && !me) me = budget.join(p);
      if (!on && me) {
        budget.leave(me);
        me = 0;
      }
    });
  });
  $effect(() => () => {
    if (me) budget.leave(me);
    me = 0;
  });
  // It moves under Full; under Calm only when it leads (a row's line always, as the comet it stands for); never under
  // Off or reduced motion.
  const run = $derived(shown && effects.moves && (effects.now === 'full' || size === 'line' || budget.lead === me));
  $effect(() => {
    if (!shown || !ring || !host || size === 'line' || !children) return;
    // Round 26, at the checks: round the first element inside that is not marked `data-beam-skip` (the line above the
    // message box that names the next thread needing her, screens/thread/NextLine.svelte, comes before the box).
    return fit(host, ring, () => ([...(host?.children ?? [])].find((e) => e !== ring && !e.hasAttribute('data-beam-skip')) as HTMLElement | undefined) ?? null);
  });
  $effect(() => {
    if (!ring || !shown) return;
    return watchSeen(ring);
  });
</script>

{#snippet layers()}
  {#if size !== 'line' || shown}<span bind:this={ring} class="bmr bm-{size} {tone}" class:wkl={size === 'line'} style:--beam-c={colour} class:on={shown} class:run class:self={!children} aria-hidden="true" data-beam={tone}>
    {#if size === 'line'}
      <span class="bml"><span class="bmm"></span></span>
    {:else if tone === 'waiting'}
      <span class="bmp"></span>
    {:else}
      <span class="bmg"><span class="bmx"><span class="bmf"><span class="bms"></span></span></span></span><span class="bme"><span class="bmf"><span class="bms"></span></span></span>
    {/if}
  </span>{/if}
{/snippet}

{#if children}
  <div class="bmh" bind:this={host}>
    {@render children()}{@render layers()}
  </div>
{:else}
  {@render layers()}
{/if}
