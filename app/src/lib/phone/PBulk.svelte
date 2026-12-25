<script lang="ts">
  // Several threads picked on a phone (SHELL-05, round 9), as the current Lumen's BulkBar: a floating bar above the tab
  // bar with how many and a round key for each thing that can be done to all of them (Done, Snooze, Archive) and one to
  // let go. Every key is 44 px to a finger. Loaded while something is picked.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { picked, clearPicks, targets } from '../state/pick.svelte';
  import { archive, canArchive, doneAll, snoozeAll } from '../filing/actions';
  import { snoozeTime } from '../time';
  import { W } from '../words';
  import { WF } from '../words-filing';

  const app = useApp();
  const ids = $derived(targets(app));
  const busy = $derived(ids.filter((id) => !canArchive(app, id)).length);
  const snooze = $derived(snoozeTime(app.minute).words === '18:00' ? W.snooze : W.snoozeTomorrow);
</script>

<div class="pbk9" role="toolbar" aria-label={WF.selected(picked.size)}>
  <b class="num">{WF.selected(picked.size)}</b>
  <span class="sp"></span>
  <button class="rk k on" aria-label={W.markDone} onclick={() => doneAll(app, ids)}><Icon name="circle-check" size={19} /></button>
  <button class="rk k" aria-label={snooze} onclick={() => snoozeAll(app, ids)}><Icon name="clock" size={19} /></button>
  {#if app.has('archive')}
    <button class="rk k" aria-label={busy ? WF.someBusy(busy) : WF.archive} aria-disabled={busy > 0} onclick={() => (busy ? app.warn(WF.someBusy(busy)) : archive(app, ids))}><Icon name="archive" size={19} /></button>
  {/if}
  <button class="rk k" aria-label={WF.clear} onclick={clearPicks}><Icon name="x" size={19} /></button>
</div>
