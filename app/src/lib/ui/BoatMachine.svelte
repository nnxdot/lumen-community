<script lang="ts">
  let { size, running }: { size?: string; running: boolean } = $props();
  const count = $derived(size === 'xlarge' ? 4 : size === 'large' ? 3 : size === 'default' ? 2 : 1);
</script>

<svg class="bt-machine" class:running aria-hidden="true" viewBox="0 0 40 38">
  {#each Array(count) as _, i}
    <g transform="translate(0 {(count === 4 ? 5.5 : 8) * ((count - 1) / 2 - i) + 8})">
      <path d="M3 10L12 4Q13 3 15 3H35Q37 3 37 5V11Q37 12 36 13L28 19H5Q3 19 3 17Z" fill="var(--edge)" stroke="currentColor" stroke-linejoin="round"/>
      <path d="M3 10L12 4Q13 3 15 3H35Q36 3 36.5 4L27 11H3Z" fill="var(--case)" stroke="currentColor" stroke-linejoin="round"/>
      <rect x="2.5" y="10" width="26" height="9.5" rx="2.5" fill="var(--color-pop)" stroke="currentColor" stroke-width="1.2"/>
      <path d="M6.5 13.5v2.6m3-2.6v2.6m3-2.6v2.6m3-2.6v2.6" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
      <circle cx="24" cy="14.7" r="1.6" fill="var(--led)"/>
      <path d="M15 5.8h12M12 7.8h12" stroke="currentColor" opacity=".42" stroke-linecap="round"/>
    </g>
  {/each}
</svg>

<style>
  .bt-machine {
    width: 33px;
    flex: none;
    color: var(--color-m1);
    --case: color-mix(in srgb, currentColor 20%, var(--color-pop));
    --edge: color-mix(in srgb, currentColor 70%, var(--color-pop));
    --led: var(--color-ask);
  }
  .running { --led: var(--color-meter-ok); }
  .running, :global(.bt-rn:is(:hover, [aria-expanded=true])) .bt-machine { color: var(--color-ask); }
  @container (max-width: 316px) { .bt-machine { width: 26px; } }
</style>
