<script lang="ts">
  // Several threads picked in the Inbox (SHELL-05, round 9), as the current Lumen's BulkDetail: how many, and one key
  // for each thing that can be done to all of them at once, with one Undo in the toast. Archive waits for every picked
  // thread to have finished (a request is never put out of sight). Beside the list on a computer and on a Fold's right
  // page. Loaded when first shown.
  import { dragRegion } from '../shell/window.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';
  import { picked, clearPicks, targets } from '../state/pick.svelte';
  import { archive, canArchive, doneAll, snoozeAll } from '../filing/actions';
  import { snoozeTime } from '../time';
  import { W } from '../words';
  import { WF } from '../words-filing';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  const ids = $derived(targets(app));
  const busy = $derived(ids.filter((id) => !canArchive(app, id)).length);
  const anyLeft = $derived(ids.some((id) => !app.shells.get(id)?.done));
  const until = $derived(snoozeTime(app.minute).words);
  const computer = $derived(app.layout === 'computer');
</script>

{#if !fold}<div class="dh" data-tauri-drag-region={dragRegion}></div>{/if}
<div class="bk9" class:fold role="region" aria-label={WF.selected(picked.size)}>
  <span class="bk9i"><Icon name="list-checks" size={22} /></span>
  <h2 class="bk9t num">{WF.selected(ids.length)}</h2>
  <div class="bk9k">
    <button class="btn pri k" disabled={!anyLeft} onclick={() => doneAll(app, ids)}><Icon name="circle-check" size={15} />{W.markDone}{#if computer}<Kbd k="Ctrl+Shift+E" cap />{/if}</button>
    <button class="btn out k" onclick={() => snoozeAll(app, ids)}><Icon name="clock" size={15} />{until === '18:00' ? W.snooze : W.snoozeTomorrow}</button>
    {#if app.has('archive')}
      <button class="btn out k" aria-disabled={busy > 0} data-tip={busy ? WF.someBusy(busy) : undefined} onclick={() => !busy && archive(app, ids)}><Icon name="archive" size={15} />{WF.archive}</button>
    {/if}
  </div>
  {#if busy && app.has('archive')}<p class="bk9n">{WF.someBusy(busy)}</p>{/if}
  <button class="lk k bk9c" onclick={clearPicks}>{WF.clear}{#if computer}<Kbd k="Esc" cap />{/if}</button>
</div>
