<script lang="ts">
  // r16-devin: an agent that isn't installed says so usefully wherever its state shows (Settings → Agents on a
  // computer and a phone, the first open, New thread's agent menu): "Not installed on <computer>", one line of what it
  // is, Install… (Lumen's own install flow, AGENTSETUP.md) where Lumen can install it, Choose its program… on the
  // computer's own app, and Learn more (its own page). On touch, where no tip shows, where Lumen looked is a quiet
  // line of its own. Sam: "Devin is broken it just says Not found and no other info".
  import './icons-setup';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import type { Agent } from '../../protocol/types';
  import { openAgentFix } from '../../state/agent-jobs.svelte';
  import { openLink } from '../../state/link';
  import { missingPlan, wantMissingPlan } from '../../state/agent-missing.svelte';
  import { SITES, WM } from './words-missing';
  import { WA } from './words-setup';
  import './agent-missing.css';
  import { useOn } from '../../agents-there/on';

  /** compact: the first open and New thread's menu, where the row's own name is beside it. */
  let { agent: a, compact = false, onAct }: { agent: Agent; compact?: boolean; onAct?: () => void } = $props();
  const app = useApp();
  const on = useOn(app);
  const touch = $derived(app.layout !== 'computer');
  const base = $derived(a.base ?? a.id);
  const acp = $derived(a.id.startsWith('acp:'));
  const plan = $derived(missingPlan(app, a, on.key(a.id)));
  $effect(() => wantMissingPlan(app, a, on.key(a.id), (agentId) => on.call('agent.plan', { agentId })));
  const computer = $derived(on.name || (app.machines.find((m) => m.self)?.name ?? app.machineName));
  // The agents this computer's engine installs (its tables), and an ACP agent, whose plan says how or why not.
  const installs = $derived(app.has('agent-setup') && (acp || ['claude', 'codex', 'cursor', 'opencode', 'antigravity', 'muse', 'devin', 'pi'].includes(base)));
  const local = $derived(!app.client && !on.machineId);
  const site = $derived(plan?.site ?? SITES[base] ?? (acp ? 'https://agentclientprotocol.com' : ''));
  const about = $derived(WM.about(base, acp));
  const looked = $derived(plan?.lookedIn ? WM.looked(plan.lookedFor ?? [], plan.lookedIn, computer) : '');
  function fix(kind: 'install' | 'path') {
    onAct?.();
    openAgentFix(app, a.id, kind, on.machineId);
  }
</script>

<div class="amiss" class:compact class:touch data-missing={a.id}>
  <p class="amw"><b>{WM.notOn(computer)}</b>{#if about}{' '}<span>{about}</span>{/if}</p>
  {#if touch && looked}<p class="amlk">{looked}</p>{/if}
  <div class="amkeys">
    {#if installs}<button class="btn out sm k" aria-label={WM.installAbout(a.name)} onclick={() => fix('install')}><Icon name="s9a-download" size={14} />{WM.install}</button>{/if}
    {#if installs && local && !touch && !acp && !compact}<button class="lk k" onclick={() => fix('path')}>{WA.choosePath}</button>{/if}
    {#if site}<button class="lk k amlm" aria-label={WM.learnMoreAbout(a.name)} onclick={() => openLink(site)}>{WM.learnMore}<Icon name="external-link" size={13} /></button>{/if}
  </div>
</div>
