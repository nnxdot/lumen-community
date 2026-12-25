<script lang="ts">
  import Icon from './Icon.svelte';
  let { busy, size = 13 }: { busy: boolean; size?: number } = $props();
  let glyph: HTMLSpanElement;
  $effect(() => {
    if (!busy || document.documentElement.dataset.effects === 'off' || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    // Finish the current revolution even for a cached response.
    const spin = glyph.animate([{ transform: 'rotate(0deg)' }, { transform: 'rotate(360deg)' }], { duration: 720, iterations: Infinity });
    return () => spin.effect?.updateTiming({ iterations: Math.floor(Number(spin.currentTime) / 720) + 1 });
  });
</script>
<span bind:this={glyph} aria-hidden="true" class:busy><Icon name="refresh-cw" {size} /></span>
<style>
  span { display: inline-flex; flex: none; }
  .busy { color: var(--color-acc); }
</style>
