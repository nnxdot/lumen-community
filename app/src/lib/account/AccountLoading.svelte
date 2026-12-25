<script lang="ts">
  // Keep the same footprint through the module, account and profile requests.
  let { profile = false }: { profile?: boolean } = $props();
</script>

<div class="pending" class:profilePending={profile} role="status">
  <span class="sr">{profile ? 'Loading profile…' : 'Loading account…'}</span>
  <div aria-hidden="true">
    <div class="title"><i></i></div>
    <div class="card">
      {#if profile}<div class="pending-cover"></div>{/if}
      <div class="identity">
        <i class="avatar"></i>
        <div><i></i><i></i></div>
      </div>
      {#if profile}
        <div class="activity"><i></i><i></i></div>
      {/if}
    </div>
  </div>
</div>

<style>
  .pending { width: 100%; }
  .title { display: flex; align-items: center; margin: 14px 0 8px; height: 20px; }
  .profilePending .title { height: 34px; }
  @media (pointer: coarse) { .profilePending .title { height: 44px; } }
  i { display: block; width: min(120px, 50%); height: 10px; border-radius: var(--radius-pill); background: var(--color-line); }
  i + i { margin-top: 9px; width: 72%; opacity: .65; }
  .card { overflow: hidden; }
  .pending-cover { aspect-ratio: 1200/336; background: var(--color-hov); }
  .identity { display: flex; gap: 10px; align-items: center; padding: 14px; }
  .identity div { flex: 1; }
  .avatar { width: 40px; height: 40px; }
  .profilePending .avatar { width: 72px; height: 72px; margin-top: -44px; border: 4px solid var(--color-g); }
  .activity { padding: 14px; }
  .activity i + i { width: 100%; height: 120px; border-radius: var(--radius-12); background: var(--color-hov); }
</style>
