<script lang="ts">
  let { label, detail = false, diff = false }: { label: string; detail?: boolean; diff?: boolean } = $props();
</script>

<div class="git-wait" class:detail class:diff role="status" aria-label={label} aria-busy="true">
  {#if detail}
    <div class="heading" aria-hidden="true"><i></i><i></i></div>
  {/if}
  {#each [72, 56, 88, 63, 79, 52] as width}
    <div class="line" aria-hidden="true">
      {#if !diff}<i class="dot"></i>{/if}
      <div class="words"><i style:width={width + '%'}></i>{#if !diff}<i style:width={Math.round(width * 0.55) + '%'}></i>{/if}</div>
    </div>
  {/each}
</div>

<style>
  .git-wait { margin: 8px 0; width: 100%; min-width: 0; color: var(--color-m1); pointer-events: none; }
  .line { display: flex; gap: 10px; padding: 12px; align-items: flex-start; }
  .line + .line { border-top: 1px solid var(--color-rule); }
  .words { flex: 1; min-width: 0; }
  .git-wait i { display: block; height: 11px; border-radius: var(--radius-4); background: color-mix(in srgb, currentColor 16%, transparent); }
  .git-wait .dot { flex: none; width: 15px; height: 15px; border-radius: 50%; }
  .git-wait i+i { height: 8px; opacity: .7; margin-top: 8px; }
  .heading { padding: 8px 12px 17px; }
  .heading i:first-child { width: 82%; height: 21px; }
  .heading i+i { width: 45%; height: 12px; }
  .detail .line { padding-block: 18px; }
  .detail .dot { width: 24px; height: 24px; }
  .diff .line { padding-block: 5px; border: 0; }
  @media (prefers-reduced-motion: no-preference) {
    :global(html[data-effects='full']:not([data-covered])) .git-wait { animation: breathe 1.6s ease-in-out infinite alternate; }
  }
  @keyframes breathe { to { opacity: .52; } }
</style>
