<script lang="ts">
  import UpdateArt from './UpdateArt.svelte';
  // R22 (drawings r22-agents foot-*-ph): a phone has no list foot. On the Machines page an "N updates" row under the
  // find field opens a sheet with the same groups and a full-width Update all.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import UpdatesList from './UpdatesList.svelte';
  import { WAV } from './words-agentsview';
  import { loadAll } from './store.svelte';
  import { waitingNow } from './snooze.svelte';
  import './agentsview.css';
  import '../screens/settings/icons-setup';

  const app = useApp();
  // Round 27 (Sam's 59): put off on this device, the row waits as the computer's key does.
  const w = $derived(waitingNow(app));
  const u = $derived(w.u);
  let open = $state(false);
  $effect(() => {
    void app.machines.length;
    loadAll(app);
  });
</script>

{#if (u.total && !w.on) || open}
  <button class="upd-row k" onclick={() => (open = true)} data-updates-row={u.total}>
    <UpdateArt small />
    <span class="upd-w"><b>{WAV.rowUpdates(u.total)}</b><span class="upd-sub">{WAV.rowUpdatesSub(u.machines)}{#if u.failed}<span class="avc-f">{' · '}{WAV.failed(u.failed)}</span>{/if}</span></span>
    {#if u.failed}<em aria-hidden="true"></em>{/if}
    <Icon name="chevron-right" size={16} />
  </button>
  {#if open}<R9Sheet title={WAV.head(u.total)} onClose={() => (open = false)} cls="upd-sheet"><UpdatesList sheet onClose={() => (open = false)} /></R9Sheet>{/if}
{/if}
