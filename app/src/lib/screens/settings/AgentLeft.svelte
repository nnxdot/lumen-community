<script lang="ts">
  // What is left of an agent's limit (POLISH.md 22, 66): "34% left this week" in the meter's colour over a 4 px bar in
  // the meter's colours, from the first window the engine sends (left.ts, as before). Nothing where the engine could
  // not read the limit.
  import { useApp } from '../../state/context';
  import { WS } from '../../words-settings';
  import { WR } from '../../words-settings-r5';
  import { leftOf, meterTone } from './left';
  import { tightest } from '../../usage';

  // Round 26 (Sam's 27): `lowest` shows the limit with the least left (the one the agent stops at first), as the
  // agents list's one bar does; without it, the first window, as before.
  let { agentId, bar = true, lowest = false }: { agentId: string; bar?: boolean; lowest?: boolean } = $props();
  const app = useApp();
  const tight = $derived(lowest ? tightest(app.usage.find((x) => x.agentId === agentId)) : null);
  const left = $derived(tight ? tight.left : leftOf(app.usage, agentId));
  const win = $derived(tight ? tight.window.name : app.usage.find((x) => x.agentId === agentId)?.windows[0]?.name);
</script>

{#if left !== null}
  <span class="aleft" class:stack={bar} data-tip={WS.leftOf(left)}>
    <span class="num"><b class="mtx-{meterTone(left)}">{WS.left(left)}</b>{#if bar && win}<span class="awin">{' '}{WR.windows[win] ?? ''}</span>{/if}</span>
    {#if bar}<span class="abar" aria-hidden="true"><b class="mt-{meterTone(left)}" style:width="{left}%"></b></span>{/if}
  </span>
{/if}
