<script lang="ts">
  import { program } from '../daybreak';
  let { model, compact = false }: { model?: string; compact?: boolean } = $props();
  const mode = $derived(program(model));
</script>

{#if mode}
  <span class="db-mark" class:compact role="img" aria-label={'Daybreak ' + mode} data-tip={'Daybreak ' + mode}>
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" aria-hidden="true"><path d="M2 17h20M5 21h14M6 17a6 6 0 1 1 12 0M12 3v4M4.3 7.3l2 2M19.7 7.3l-2 2M2 12.5l1.5.5M22 12.5l-1.5.5"/></svg>
    {#if !compact}Daybreak {mode}{/if}
  </span>
{/if}

<style>
  .db-mark { display:inline-flex; align-items:center; flex:none; gap:4px; vertical-align:middle; color:var(--color-amber); font-size:11.5px; font-weight:600; line-height:16px; white-space:nowrap }
  .db-mark:not(.compact) { border-radius:var(--radius-pill); padding:1px 7px; background:color-mix(in srgb,var(--color-amber) 10%,transparent) }
  .compact { margin-inline-start:3px }
</style>
