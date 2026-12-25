<script lang="ts">
  // Static artwork from @winkfold/avatars 2.5.0, Blots, MIT. See static/winkfold-license.txt.
  // Only the local SVG bodies are rendered. No server or user-provided markup.
  import art from './blots.json';
  import { expression, tint } from '../bots/palette';
  let { color, blot, mark = '', animate = false }: {
    color: string; blot?: string; mark?: string; animate?: boolean;
  } = $props();
  const key = $derived(expression(blot, mark));
</script>
<svg class="blot" class:animate aria-hidden="true" data-blot={key} viewBox="0 0 100 100" fill="none" stroke="none" style:color={tint(color)}>
  {@html art[key]}
</svg>
<style>
  .blot { display:block; width:100%; height:100%; flex:none; }
  @media (prefers-reduced-motion: no-preference) {
    :global(:root:not([data-effects="off"]):not([data-covered])) .animate :global([data-part="eyes"]) {
      transform-origin:center;transform-box:fill-box;animation:blink 5.7s ease infinite;
    }
  }
  @keyframes blink { 0%,93%,98%,100%{transform:scaleY(1)}95%{transform:scaleY(.08)} }
</style>
