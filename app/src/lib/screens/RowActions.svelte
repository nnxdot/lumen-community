<script lang="ts">
  // A row's quick actions on a computer (POLISH.md 40, lane A): Done, Snooze and Pin as a small raised bar where the
  // time was, on the row under the pointer and on the row with keyboard focus (ListColumn draws it only there). Only the selected
  // row's keys are in the tab order, so Tab goes from the row to its Done, Snooze and Pin. A phone keeps its swipes.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WL } from '../words-lists';

  let { id, focusable }: { id: string; focusable: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const ti = $derived(focusable ? 0 : -1);
  async function pin() {
    // Pinning is round 2's (PROTOCOL-2.md); its words and toast load with it.
    const { togglePin } = await import('../state/work.svelte');
    await togglePin(app, id);
  }
</script>

{#if s}
  <span class="qa" role="group" aria-label={WL.quick}>
    {#if !s.done}
      <button class="k ok" tabindex={ti} aria-label={WL.qaDone} data-tip={WL.qaDone} onclick={() => app.markDone(id)}><Icon name="circle-check" size={15} /></button>
      <button class="k" tabindex={ti} aria-label={WL.qaSnooze} data-tip={WL.qaSnooze} onclick={() => app.snooze(id)}><Icon name="clock" size={15} /></button>
    {/if}
    {#if app.has('pin')}
      <button class="k" tabindex={ti} aria-label={s.pinned ? WL.qaUnpin : WL.qaPin} aria-pressed={s.pinned} data-tip={s.pinned ? WL.qaUnpin : WL.qaPin} onclick={pin}><Icon name="pin" size={15} /></button>
    {/if}
  </span>
{/if}
