<script lang="ts">
  // R22 (drawings r22-agents foot-*): the update key in the list's foot, just left of the machines key. It shows only
  // when something can be updated on a computer of the set: a rocket and the count, a red point when one failed.
  // It opens the updates over the foot (UpdatesList.svelte). The other computers are read when the list shows and
  // every ten minutes after (store.svelte.ts).
  import { visibleInterval } from '../ui/visible-interval';
  import { useApp } from '../state/context';
  import UpdateArt from './UpdateArt.svelte';
  import Pop from '../places/Pop.svelte';
  import { ups } from '../state/updates.svelte';
  import { WU } from '../words-updates';
  import UpdateSlot from '../screens/UpdateSlot.svelte';
  import UpdatesList from './UpdatesList.svelte';
  import { WAV } from './words-agentsview';
  import { loadAll } from './store.svelte';
  import { waitingNow } from './snooze.svelte';
  import { cap } from '../words';
  import './agentsview.css';
  import '../screens/settings/icons-setup';

  const app = useApp();
  // Round 27 (Sam's 59): while the updates listed are put off on this device (Not now), the key is not in the foot.
  const w = $derived(waitingNow(app));
  const u = $derived(w.u);
  let open = $state(false);
  const listed = $derived((u.total > 0 && !w.on) || open);
  const local = $derived(app.has('updates') ? ups(app).s : null);
  const notice = $derived(local?.wentBack ? WU.stripBack(local.wentBack.to) : local?.changed ? WU.stripChanged(local.changed.build) : '');
  const tip = $derived([WAV.keyTip(u.total), notice].filter(Boolean).join(' · '));
  let key: HTMLButtonElement | undefined = $state();
  $effect(() => {
    void app.machines.length;
    loadAll(app);
    return visibleInterval(() => loadAll(app), 600_000);
  });
</script>

<!-- Round 25 (lane fix): kept while its list is open, so an update that just finished is seen to finish there. -->
<UpdateSlot mode={listed ? 'combined' : 'notice'} />
{#if listed}
  <button class="pl-upk k" class:failed={!!u.failed || !!local?.wentBack} class:on={open} bind:this={key} aria-haspopup="dialog" aria-expanded={open} aria-label="{tip}{u.failed ? `, ${WAV.failed(u.failed)}` : ''}" data-tip={open ? undefined : tip} onclick={() => (open = !open)}>
    <UpdateArt small /><span class="num">{cap(u.total)}</span>
  </button>
  {#if open && key}<Pop anchor={key} label={WAV.head(u.total)} place="above" align="start" width={420} focusFirst={false} onClose={() => (open = false)} cls="upd-popw"><UpdatesList {notice} onClose={() => (open = false)} /></Pop>{/if}
{/if}
