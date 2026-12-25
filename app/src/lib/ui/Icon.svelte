<script lang="ts">
  import { ICONS, VIEWS } from './icons';
  import { more, needMore } from './icons-more-load.svelte';
  import { pixelBox, pixelPath } from '../phosphor/look.svelte';
  import { setGlyph } from '../theme/iconset.svelte';
  // Solar Bold Duotone (round 14, lane solar; tools/icons.mjs): each icon filled in the text's colour in its own box,
  // its second layer at Solar's own opacity. The project tiles' marks (`pj-`) are Lucide and stay stroked
  // (ui/icons-proj.ts). An icon the first script doesn't carry asks for the rest (ui/icons-more-load.svelte.ts).
  // Round 16 (lane phosphor): under a theme with pixel icons (data-look-icons="pixel") every icon is its 9x9 glyph
  // instead (phosphor/pixel-icons.ts), in whole squares in the same box, live as the attribute changes.
  let { name, size = 16, class: cls = '', fill = false }: { name: string; size?: number; class?: string; fill?: boolean } = $props();
  const lu = $derived(name.startsWith('pj-'));
  const px = $derived(pixelPath(name));
  // Round 17: under a theme's icon set (data-look-icons="set") the set's glyph, cleaned by the engine.
  const sg = $derived(px ? null : setGlyph(name));
  const body = $derived.by(() => {
    void more.v;
    if (px) return '';
    const b = ICONS[name];
    if (b === undefined) needMore(name);
    return b ?? '';
  });
</script>

{#if sg}
  <svg class="ic st {cls}" data-i={name} viewBox="0 0 {sg.width} {sg.height}" width={size} height={size} style:width="{size}px" style:height="{size}px" aria-hidden="true">{@html sg.body}</svg>
{:else if px}
  <svg class="ic px {cls}" data-i={name} viewBox={pixelBox(size).view} width={size} height={size} style:width="{size}px" style:height="{size}px" aria-hidden="true"><path d={px} fill="currentColor" shape-rendering="crispEdges" /></svg>
{:else}
  <svg class="ic {lu ? 'lu' : 'sol'} {cls}" data-i={name} viewBox={VIEWS[name] ?? '0 0 24 24'} width={size} height={size} style:width="{size}px" style:height="{size}px" style:fill={fill && lu ? 'currentColor' : null} aria-hidden="true">{@html lu ? body : `<g fill="currentColor" stroke="none">${body}</g>`}</svg>
{/if}
