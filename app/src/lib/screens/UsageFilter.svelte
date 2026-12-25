<script lang="ts">
  import { usagePop, toggleUnused } from '../state/usage.svelte';
  let { compact = false }: { compact?: boolean } = $props();
</script>

<button type="button" class="usage-filter k" class:compact role="switch" aria-checked={usagePop.hideUnused}
  onclick={(event) => { event.stopPropagation(); toggleUnused(); }}>
  Hide unused subscriptions
  <span aria-hidden="true"></span>
</button>

<style>
  .usage-filter {
    display: flex; flex: none; align-items: center; justify-content: space-between; gap: 6px;
    width: 100%; min-height: 36px; padding: 4px 16px; border-bottom: 1px solid var(--rule);
    font-size: 13px; font-weight: 500; color: var(--color-tx); text-align: start;
  }
  .compact { margin: 9px 0 -6px; padding: 5px 0 0; border-top: 1px solid var(--rule); border-bottom: 0; font-size: 12px; }
  .usage-filter span {
    width: 28px; height: 16px; padding: 2px; border-radius: var(--radius-pill);
    flex: none; background: var(--color-ctl);
  }
  .usage-filter span::after {
    content: ''; display: block; width: 12px; height: 12px; border-radius: 50%; background: var(--color-knob);
  }
  [aria-checked=true] span { background: var(--color-acc); }
  [aria-checked=true] span::after { margin-inline-start: auto; background: var(--color-knob-on); }
  :global(.insheet) .usage-filter, :global(.ph) .usage-filter { min-height: 44px; padding-inline: 0; font-size: 14px; }
</style>
