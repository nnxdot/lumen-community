<script lang="ts">
  // Round 27 (Sam's 62, drawing 4-cloud-marks.html): a cloud provider's own mark, where its name shows (its card in
  // Settings → Cloud, a server's row, a new server's sheet, a cloud computer's card in Devices). The provider's
  // published mark from static/clouds/ (its NOTICE), loaded by the browser when first shown, on the corner the place
  // gives (`--clmk-r`); under pixel icons (Phosphor) its 9 by 9 mark in the theme's ink on the theme's tile, as an
  // agent's is. A picture: the provider's name is always the words beside it.
  import type { CloudProvider } from '../protocol/types';
  import { phos } from '../phosphor/look.svelte';
  import { PIXEL } from './marks-pixel';

  let { provider, size = 30, cls = '', radius }: { provider: CloudProvider; size?: number; cls?: string; radius?: string } = $props();
  const cell = $derived(Math.max(1, Math.round((size * 0.62) / 9)));
  let broken = $state(false);
</script>

<span class="clmk {provider} {cls}" class:px={phos.pixel || broken} style:width="{size}px" style:height="{size}px" style:--clmk-r={radius} data-provider={provider} aria-hidden="true"
  >{#if phos.pixel || broken}<svg viewBox="0 0 9 9" width={cell * 9} height={cell * 9} aria-hidden="true"><path d={PIXEL[provider]} fill="currentColor" shape-rendering="crispEdges" /></svg>{:else}<img src="/clouds/{provider}.svg" alt="" width={size} height={size} draggable="false" onerror={() => (broken = true)} />{/if}</span
>

<style>
  .clmk {
    position: relative;
    display: inline-grid;
    place-items: center;
    flex: none;
    overflow: hidden;
    border-radius: var(--clmk-r, var(--radius-8));
    background: var(--color-s1);
  }
  .clmk > img {
    display: block;
    width: 100%;
    height: 100%;
  }
  /* Azure's mark is on white: a hairline holds its edge on a light card. */
  .clmk.azure:not(.px)::after {
    content: '';
    position: absolute;
    inset: 0;
    border-radius: inherit;
    box-shadow: inset 0 0 0 1px var(--color-line);
    pointer-events: none;
  }
  :global(:root[data-theme='dark']) .clmk.azure:not(.px)::after {
    box-shadow: none;
  }
  /* Pixel icons: the theme's tile and its ink, Hetzner's in the theme's red, the others' in its blue. */
  .clmk.px {
    color: var(--color-blue);
  }
  .clmk.px.hetzner {
    color: var(--color-red);
  }
  .clmk.px > svg {
    display: block;
  }
</style>
