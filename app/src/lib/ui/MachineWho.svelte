<script lang="ts">
  // Who is at work on a machine (polish 18): the marks of the agents whose threads are working there (a bot's face),
  // 15 px, before the machine's dot. Read from the threads' shells; a string key, so it redraws only when the set
  // changes, and nothing is read while no agent works anywhere. Three at most, then "+n".
  import { useApp } from '../state/context';
  import AgentPic from './AgentPic.svelte';
  import { WB } from '../words';

  let { machineId }: { machineId: string } = $props();
  const app = useApp();
  const key = $derived.by(() => {
    if (!app.working) return '';
    const s = new Set<string>();
    for (const t of app.shells.values()) if (t.run === 'working' && t.machineId === machineId) s.add(t.agentId);
    return [...s].join('\u0001');
  });
  const who = $derived(key ? key.split('\u0001') : []);
  const words = $derived(who.length ? WB.workingOn(who.map((a) => app.agentName(a))) : '');
</script>

{#if who.length}
  <span class="mwho" role="img" aria-label={words} data-tip={words}>
    {#each who.slice(0, 3) as a (a)}<AgentPic agentId={a} size={15} face="machine" />{/each}{#if who.length > 3}<span class="more">+{who.length - 3}</span>{/if}
  </span>
{/if}
