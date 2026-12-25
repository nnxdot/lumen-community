<script lang="ts">
  // Inbox zero on a phone, at the top of its list (POLISH.md 20, lane A): Lumen's mark at 56 px (still), then the day's
  // figures. Round 9: the figures are the list's own (state/day.svelte.ts): "done today" counts the "Done today" rows
  // under it, "still working" the threads at work, "failed" shows only when a thread failed today and is not done. A
  // computer and a Fold say inbox zero beside the list instead (ZeroPage). When it arrives after the last item
  // (`arrive`, POLISH.md 57) it rises in (lists.css). Loaded only when inbox zero first shows.
  import { useApp } from '../state/context';
  import Mark from '../ui/Mark.svelte';
  import { W, n0 } from '../words';
  import { WL } from '../words-lists';
  import { doneFigure, today } from '../state/day.svelte';

  let { arrive = false }: { arrive?: boolean } = $props();
  const app = useApp();
  const done = $derived(doneFigure(app));
  const failed = $derived(today.t?.failed ?? 0);
</script>

<div class="zero" class:in={arrive}>
  <Mark size={56} class="zmark" />
  <b>{W.zeroTitle}</b>
  {#if done !== null}
    <div class="zt">
      <span class="g"><b>{n0(done)}</b>{WL.dayDone}</span>
      <span><b>{n0(app.working)}</b>{WL.dayWorking}</span>
      {#if failed > 0}<span class="r n"><b>{n0(failed)}</b>{WL.dayFailed}</span>{/if}
    </div>
  {/if}
  <span class="zs">{W.zeroText}</span>
  <button class="btn out k" onclick={() => app.setInboxScope('All')}>{W.seeAll}</button>
</div>
