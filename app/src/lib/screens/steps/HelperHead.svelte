<script lang="ts">
  // Desktop helpers have their own control. On mobile, the running status sheet hosts them.
  import type { Snippet } from 'svelte';
  import { panelHelpers } from './helper-wait';
  import { useApp } from '../../state/context';
  import { sidesOf } from '../side/side.svelte';

  let { id, phone = false, children }: { id: string; phone?: boolean; children?: Snippet<[number]> } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  const detail = $derived(app.detail?.id === id ? app.detail : undefined);
  const last = $derived(detail?.lastAgent);
  $effect(() => {
    if (app.shells.get(id)?.waitingOn?.agents || last?.steps.some(s => s.thread && s.state === 'running')) sides.load(id);
  });
  const active = $derived(detail ? panelHelpers(last?.steps ?? [], detail.entries, sides.byOwner.get(id) ?? []) : []);
</script>

{#if active.length && (!phone || app.shells.get(id)?.run !== 'working')}
  {#key id}
    {#await import('./HelperPanel.svelte') then panel}
      <panel.default {id} {phone} {active} steps={last?.steps ?? []} />
    {/await}
  {/key}
{:else}
  {@render children?.(active.length)}
{/if}
