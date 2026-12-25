<script lang="ts">
  // One of the viewer's own icons (icons-media.ts), drawn as the app's Icon draws its own; under a theme with pixel
  // icons (round 16, lane phosphor) its 9x9 glyph, named "media:<name>" in phosphor/pixel-icons.ts.
  import { MICONS } from './icons-media';
  import { pixelBox, pixelPath } from '../phosphor/look.svelte';
  import { setGlyph } from '../theme/iconset.svelte';
  let { name, size = 16 }: { name: string; size?: number } = $props();
  const px = $derived(pixelPath('media:' + name));
  const sg = $derived(px ? null : setGlyph('media:' + name));
</script>

{#if sg}
  <svg class="ic st" data-i={'media:' + name} viewBox="0 0 {sg.width} {sg.height}" width={size} height={size} style:width="{size}px" style:height="{size}px" aria-hidden="true">{@html sg.body}</svg>
{:else if px}
  <svg class="ic px" data-i={'media:' + name} viewBox={pixelBox(size).view} width={size} height={size} style:width="{size}px" style:height="{size}px" aria-hidden="true"><path d={px} fill="currentColor" shape-rendering="crispEdges" /></svg>
{:else}
  <svg class="ic" viewBox="0 0 24 24" width={size} height={size} style:width="{size}px" style:height="{size}px" aria-hidden="true">{@html MICONS[name] ?? ''}</svg>
{/if}
