<script lang="ts">
  // "62% left" after an agent's name in New thread (POLISH.md 33): 11 px, weight 600, in the meter's colours (on a
  // chosen chip, the chip's own white). Nothing where the engine does not know the agent's limit.
  import { useApp } from '../state/context';
  import { WS } from '../words-settings';
  import { leftOf, meterTone } from './settings/left';

  // Round 22: usage is this computer's own (it carries no computer), so nothing is said of an agent on another one.
  let { agentId, machineId }: { agentId: string; machineId?: string } = $props();
  const app = useApp();
  const far = $derived(!!machineId && !app.machine(machineId)?.self);
  const left = $derived(far ? null : leftOf(app.usage, agentId));
</script>

{#if left !== null}<span class="nleft mtx-{meterTone(left)}" data-tip={WS.leftOf(left)}>{WS.left(left)}</span>{/if}
