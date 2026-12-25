<script lang="ts">
  let { count }: { count: number } = $props();
</script>
{#key count}
<span class="ticket-count" aria-label={count + (count === 1 ? ' reset ticket' : ' reset tickets')}>
  <svg aria-hidden="true" width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><path d="M1 3h14v3a2 2 0 0 0 0 4v3H1v-3a2 2 0 0 0 0-4zM10 3v2m0 2v2m0 2v2"/></svg>{count}
</span>
{/key}
<style>
  .ticket-count { display:inline-flex; gap:3px; flex:none; align-items:center; background:var(--color-acc-pale); color:var(--color-acc-tx); font-size:12px; font-weight:600; padding:2px 5px; border-radius:var(--radius-7); line-height:15px; }
</style>
