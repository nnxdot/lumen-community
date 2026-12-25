<script lang="ts">
  // How loud she is, as bars (bots-call.png): each bar a fixed share of the level, drawn by `transform` only. With no
  // level from the system the bars rest at their own heights and do not move.
  let { n = 0, bars = 24, tall = false }: { n?: number; bars?: number; tall?: boolean } = $props();
  // A fixed, uneven shape, so the bars read as a voice and not a meter.
  const SHAPE = [0.45, 0.7, 0.55, 0.9, 0.6, 1, 0.5, 0.8, 0.4, 0.95, 0.65, 0.75, 0.5, 0.85, 0.6, 1, 0.45, 0.7, 0.9, 0.55, 0.8, 0.5, 0.65, 0.4];
  const shape = $derived(Array.from({ length: bars }, (_, i) => SHAPE[i % SHAPE.length]));
  const k = $derived(n > 0 ? 0.35 + 0.65 * Math.min(1, n) : 0.6);
</script>

<span class="vlev" class:tall aria-hidden="true">{#each shape as s, i (i)}<i style:transform="scaleY({Math.max(0.18, s * k).toFixed(2)})"></i>{/each}</span>
