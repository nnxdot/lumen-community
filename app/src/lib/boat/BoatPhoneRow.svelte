<script lang="ts">
  // Round 26, lane boat: a phone has no bottom bar key. On its Machines page, a row says how many sandboxes run and
  // opens the sheet of them all. Nothing while the add-on is off.
  import type { Component } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { boatOf } from './store.svelte';
  import { WB, usd } from '../words-r26-boat';
  import './boat.css';

  const app = useApp();
  const st = boatOf(app);
  $effect(() => st.hold());
  const n = $derived(st.running.length);
  const m = $derived(st.s?.month);
  let Sheet = $state.raw<Component<{ onClose: () => void }> | null>(null);
  let open = $state(false);
  async function show() {
    Sheet ??= (await import('./BoatSheet.svelte')).default;
    open = true;
  }
</script>

{#if st.shown}
  <button class="bt-prow k" onclick={show} data-boat-row={n}>
    <span class="bt-pic" aria-hidden="true"><Icon name="boat" size={19} /></span>
    <span class="bt-pw"><b class="ell">{WB.row(n)}</b><small class="ell">{WB.rowSub(st.stopped.length, m ? WB.month(usd(m.used), m.of !== undefined ? usd(m.of) : undefined) : undefined)}</small></span>
    {#if n}<i class="bt-dot" aria-hidden="true"></i>{/if}
    <Icon name="chevron-right" size={16} class="chev" />
  </button>
  {#if open && Sheet}<Sheet onClose={() => (open = false)} />{/if}
{/if}
