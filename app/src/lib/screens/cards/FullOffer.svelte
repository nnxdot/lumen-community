<script lang="ts">
  // THREAD-07: the Full access offer, as the current Lumen has it: "More ways to allow" opens a box that says what
  // Full access means, with Allow everything (Full access) as a key that is held, never one press. Not offered on a
  // thread already at Full access.
  import { useApp } from '../../state/context';
  import type { RequestPending } from '../../protocol/types';
  import Icon from '../../ui/Icon.svelte';
  import { WKR as WK } from '../../words-cards-req';

  // A plan's card gives its own words and what the held key does (Approve with Full access).
  let { id, pd, phone = false, more = WK.more, key = WK.allowAll, onAll }: { id: string; pd: RequestPending; phone?: boolean; more?: string; key?: string; onAll?: () => unknown } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  let open = $state(false);
</script>

{#if s && s.access !== 'fullAccess'}
  <div class="fullo" class:ph1={phone}>
    <button class="lk k more" aria-expanded={open} onclick={() => (open = !open)}>{more}<Icon name="chevron-down" size={14} class={open ? 'up' : ''} /></button>
    {#if open}
      {#await import('./FullBox.svelte') then M}<M.default {id} {pd} label={key} {onAll} />{/await}
    {/if}
  </div>
{/if}
