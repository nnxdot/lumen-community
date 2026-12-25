<script lang="ts">
  let { label, list = false }: { label: string; list?: boolean } = $props();
</script>

<div class="card placeholders" class:list role="status">
  <span class="sr">{label}</span>
  {#each Array(list ? 6 : 1) as _}
    <div class="placeholder" aria-hidden="true"><i></i><span><i></i><i></i></span></div>
  {/each}
</div>

<style>
  .placeholders { overflow: hidden; }
  .list { height: clamp(260px,44vh,480px); }
  .placeholder { display: flex; align-items: center; gap: 12px; padding: 12px 14px; height: 82px; }
  .placeholder + .placeholder { border-top: 1px solid var(--color-rule); }
  i { display: block; border-radius: var(--radius-pill); background: var(--color-line); height: 10px; }
  .placeholder > i { width: 32px; height: 32px; border-radius: var(--radius-8); background: var(--color-hov); }
  .placeholder span { flex: 1; }
  span i { width: 41%; }
  span i + i { width: 86%; height: 8px; margin-top: 10px; opacity: .6; }
</style>
