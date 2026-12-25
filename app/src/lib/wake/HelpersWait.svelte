<script lang="ts">
  // R25-WAKE.md: at the end of a thread's last reply, while helpers it started work after its turn ended: the thread
  // is not done, it waits on them ("Waiting on 2 helpers · Claude Code hears when each ends", and how long). The
  // engine says so in the thread's shell: its attention `working` with its run `idle`, `waitingOn` counting them.
  import type { AgentEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { stepsCss, useStepsCss } from '../screens/steps/css.svelte';
  import { duration } from '../time';
  import { WWK } from '../words-r25-wake';
  import { waitsOnHelpers } from './wait';

  let { e }: { e: AgentEntry } = $props();
  const app = useApp();
  const id = $derived(app.detail?.id);
  const s = $derived(id ? app.shells.get(id) : undefined);
  const w = $derived(waitsOnHelpers(s, app.detail?.lastAgent?.id, e.id));
  $effect(() => {
    if (w) useStepsCss();
  });
  const time = (ms: number) => duration(ms).replace(/\.\ds$/, 's');
</script>

{#if w && stepsCss.ready}
  <div class="twl" role="status">
    <Icon name="git-fork" size={15} />
    <span class="wlw ell">{WWK.waiting(w.agents ?? 1)}<span class="hwm">{' · '}{WWK.waitingMore(app.agentName(e.agentId))}</span></span>
    <span class="tm">{time(app.now - w.since)}</span>
  </div>
{/if}

<style>
  .hwm {
    color: var(--color-m2);
  }
</style>
