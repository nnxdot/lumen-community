<script lang="ts">
  // Round 25, lane fix, item 3: an update's bar. With a share done it fills to it; without one (no bytes are reported
  // yet, agents-there/progress.ts) a short run of the accent slides along it, by transform alone, so the compositor
  // moves it. Under reduced motion and Effects: Off the run stands still in the middle. Colours from the theme's tokens.
  let { percent, label }: { percent?: number; label: string } = $props();
  const known = $derived(typeof percent === 'number');
</script>

<span class="ubar" class:known role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={known ? percent : undefined}>
  {#if known}<span class="ubf" style:transform="scaleX({(percent ?? 0) / 100})"></span>{:else}<span class="ubr"></span>{/if}
</span>

<style>
  .ubar {
    position: relative;
    display: block;
    height: 4px;
    border-radius: var(--radius-pill);
    background: var(--color-rule);
    overflow: hidden;
  }
  .ubf {
    position: absolute;
    inset: 0;
    background: var(--color-acc);
    transform-origin: left center;
    transition: transform 240ms ease-out;
  }
  .ubr {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 36%;
    border-radius: inherit;
    background: var(--color-acc);
    animation: ub-slide 1.4s ease-in-out infinite;
    will-change: transform;
  }
  @keyframes ub-slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(280%);
    }
  }
  :global(:root[data-effects='off']) .ubr {
    animation: none;
    transform: translateX(90%);
  }
  :global(:root[data-page-hidden]) .ubr {
    animation-play-state: paused;
  }
  @media (prefers-reduced-motion: reduce) {
    .ubr {
      animation: none;
      transform: translateX(90%);
    }
    .ubf {
      transition: none;
    }
  }
</style>
