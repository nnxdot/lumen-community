<script lang="ts">
  // Round 27 (lane lists, Sam's 74; drawing r27-notes/7-grouping.html): a group's head when a list is grouped by
  // project, computer, agent, day or (in Threads) state. Its picture (the project's icon, the computer's with its online
  // dot, the agent's mark; none for a day or a state), its name and its count, and the chevron at its right. A press
  // (or Enter) folds it; its count stays in view folded. On a computer, a phone and the Fold.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import { W, n0 } from '../words';
  import { WR26 } from '../words-r26-inbox';
  import { WR27L } from '../words-r27-lists';
  import { machineIcon } from './computers';
  import { toggleFold } from './grouping.svelte';
  import type { DayKey, KeyHead } from './grouping';
  import type { Group } from './groups';
  import './grouping.css';

  let { x, phone = false }: { x: KeyHead; phone?: boolean } = $props();
  const app = useApp();
  const m = $derived(x.by === 'computer' ? app.machine(x.key) : undefined);
  const label = $derived.by(() => {
    if (x.by === 'project') return x.key ? (app.project(x.key)?.name ?? W.noProject) : W.noProject;
    if (x.by === 'computer') return m?.name ?? WR27L.otherComputer;
    if (x.by === 'agent') return app.agent(x.key) ? app.agentName(x.key) : WR27L.otherAgent;
    if (x.by === 'day') return WR27L.day[x.key as DayKey] ?? x.key;
    return x.key === 'other' ? WR27L.other : (WR26.group[x.key as Group] ?? x.key);
  });
  const far = $derived(!!m && !m.online && app.machines.length > 1);
</script>

<button class="gh fold k r27g" class:shut={!x.open} data-by={x.by} data-key={x.key} data-cx={x.by === 'project' && x.key ? `p:${x.key}` : undefined} aria-expanded={x.open} aria-label="{x.open ? WR27L.hideGroup(label) : WR27L.showGroup(label)}, {n0(x.n)}" onclick={() => toggleFold(app, x.fold)}>
  {#if x.by === 'project'}<ProjectIcon project={x.key ? app.project(x.key) : undefined} size={phone ? 20 : 18} />{:else if x.by === 'computer'}<Icon name={m ? machineIcon(m) : 'monitor'} size={phone ? 16 : 15} class="r27gi" />{:else if x.by === 'agent'}<span class="r27ga"><AgentPic agentId={x.key} size={phone ? 16 : 15} /></span>{/if}
  <span class="ell bidi">{label}</span><span class="gn">{n0(x.n)}</span>
  {#if x.by === 'computer' && app.machines.length > 1}<i class="r26dot" class:on={m?.online} aria-hidden="true"></i>{#if far}<span class="r27off">{WR27L.offline}</span>{/if}{/if}
  <span class="r27sp"></span><Icon name="chevron-down" size={phone ? 15 : 14} class="fch" />
</button>
