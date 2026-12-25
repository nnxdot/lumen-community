<script lang="ts">
  // An agent's state as the kit's tinted label (POLISH.md 22, 36; StateLabel's sibling, the same .stl and tones):
  // Ready green, Not signed in amber, Too old amber, Didn't start red, Not installed grey. Settings → Agents and the
  // first open use it, so an agent's state reads the same in both. r16-devin: Not installed's tip says where Lumen
  // looked (AgentMissing.svelte says the rest beside it).
  import type { Agent } from '../../protocol/types';
  import { WS } from '../../words-settings';
  import { W } from '../../words';
  import { WR12A } from './words-r12-set';
  import { useApp } from '../../state/context';
  import { missingPlan, wantMissingPlan } from '../../state/agent-missing.svelte';
  import { WM } from './words-missing';

  let { agent }: { agent: Agent } = $props();
  const app = useApp();
  const missing = $derived(!agent.installed && agent.problem !== 'not-here');
  $effect(() => {
    if (missing) wantMissingPlan(app, agent);
  });
  const plan = $derived(missing ? missingPlan(app, agent) : undefined);
  const computer = $derived(app.machines.find((m) => m.self)?.name ?? app.machineName);
  const tip = $derived(missing ? WM.looked(plan?.lookedFor ?? [], plan?.lookedIn ?? [], computer) : undefined);
  const look = $derived.by((): [string, string] => {
    // r11-more: an agent that does not run on this system (Muse on Windows) says so, quietly.
    if (agent.problem === 'not-here') return [W.agentProblem('not-here'), 'grey'];
    if (!agent.installed) return [WM.chip, 'grey'];
    // r12-settings: a new instance's own sign-in not read yet: neither Ready nor Not signed in.
    if (agent.checking) return [WR12A.checking, 'grey'];
    switch (agent.problem) {
      case undefined:
        return [WS.agentState.ready, 'green'];
      case 'not-signed-in':
        return [WS.agentState.signIn, 'amber'];
      case 'too-old':
        return [WS.agentState.old, 'amber'];
      case 'failed-to-start':
        return [WS.agentState.failed, 'red'];
      default:
        return [WS.agentState.off, 'grey'];
    }
  });
</script>

<span class="stl {look[1]} ags" data-tip={tip}>{look[0]}</span>{#if tip}<span class="sr">{tip}</span>{/if}
