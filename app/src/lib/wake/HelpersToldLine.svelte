<script lang="ts">
  import type { NoticeEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import Icon from '../ui/Icon.svelte';
  import { WWK } from '../words-r25-wake';

  let { e, agentId }: { e: NoticeEntry; agentId?: string } = $props();
  const app = useApp();
  const hs = $derived(e.helpers ?? []);
  const groups = $derived.by(() => {
    const grouped = new Map<string, { h: typeof hs[number]; count: number }>();
    for (const h of hs) {
      const key = JSON.stringify([h.agentId,h.name,h.model,h.computer,h.outcome]);
      const row = grouped.get(key);
      if (row) row.count++;
      else grouped.set(key, {h,count:1});
    }
    return [...grouped.values()];
  });
  const done = $derived(hs.every(h => h.outcome === 'finished'));
  let expanded = $state(false);
</script>

<div class="hw" data-k="helpers-told">
  {#if hs.length}
    <button class="k batch" aria-expanded={expanded} onclick={() => expanded = !expanded}>
      <span class:done><Icon name={done ? 'circle-check' : 'git-fork'} size={15}/></span>
      {#if groups.length === 1 && groups[0].h.agentId}<AgentIcon agentId={groups[0].h.agentId} size={15}/>{/if}
      <span>{#if groups.length === 1}{hs.length} {groups[0].h.name} {hs.length === 1 ? 'helper' : 'helpers'} {hs[0].outcome === 'waiting' ? 'waiting for you' : WWK.outcome(hs[0].outcome)}{:else}{hs.length} helpers · {['finished','waiting','failed','stopped'].map(o => {
        const n = hs.filter(h => h.outcome === o).length;
        return n ? n + ' ' + o : '';
      }).filter(Boolean).join(' · ')}{/if}</span>
      <Icon name={expanded ? 'chevron-up' : 'chevron-down'} size={13}/>
    </button>
    {#if expanded}
      <div class="details">
        {#each groups as { h, count }}
          <div class="line">
            {#if h.agentId}<AgentIcon agentId={h.agentId} size={15}/>{/if}
            <span>{h.name}{h.model ? ' · ' + h.model : ''}{h.computer ? ' ' + WWK.on(h.computer) : ''}{count > 1 ? ' × ' + count : ''}</span>
            <span class:done={h.outcome === 'finished'}>{h.outcome === 'waiting' ? 'waiting for you' : WWK.outcome(h.outcome)}</span>
          </div>
        {/each}
        <small>Update shared with {app.agentName(e.agentId ?? agentId)}</small>
      </div>
    {/if}
  {:else}
    {e.detail || WWK.told(app.agentName(e.agentId ?? agentId))}
  {/if}
</div>
<style>
  .hw { font-size:12.5px; color:var(--color-m1); max-width:100%; overflow-wrap:anywhere; margin:auto; width:fit-content; }
  .batch,.line { display:flex; align-items:center; gap:6px; min-height:32px; }
  .batch { justify-content:center; margin:auto; padding:4px 10px; border-radius:var(--radius-10); max-width:100%; color:inherit; font:inherit; }
  .batch:hover,.batch[aria-expanded=true] { background:var(--color-hov); }
  .batch span:first-child { display:flex; }
  .details { padding:6px 10px; }
  .line { text-align:left; }
  .line span:last-child { margin-left:auto; }
  .done { color:var(--color-green); }
  @media (pointer:coarse) { .batch { min-height:44px; } }
</style>
