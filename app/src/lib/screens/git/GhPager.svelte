<script lang="ts">
  import { tick } from 'svelte';
  import { n0 } from '../../words';
  import { WG } from './words-git';

  let { page, more, busy = false, move, first }: {
    page: number;
    more: boolean;
    busy?: boolean;
    move: (forward: boolean) => Promise<boolean>;
    first: string;
  } = $props();
  let controls = $state<HTMLElement>();
  async function turn(forward: boolean) {
    const container = controls?.parentElement;
    if (!(await move(forward))) return;
    await tick();
    if (!container?.isConnected) return;
    const row = container.querySelector<HTMLElement>(first);
    row?.focus({ preventScroll: true });
    row?.scrollIntoView({ block: 'nearest' });
  }
</script>

{#if more || page > 1}
  <nav bind:this={controls} aria-label={WG.pages} aria-busy={busy}>
    <button class="btn out k" disabled={busy || page === 1} onclick={() => turn(false)}>{WG.previous}</button>
    <span role="status">{busy ? WG.loading : WG.page(n0(page))}</span>
    <button class="btn out k" disabled={busy || !more} onclick={() => turn(true)}>{WG.next}</button>
  </nav>
{/if}

<style>
  nav {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px 4px;
    color: var(--m1);
    font-size: 12px;
  }
  :global(.touch) nav button, :global(.plist) nav button { min-height: 44px; }
</style>
