<script lang="ts">
  // Side by Side's free place (SHELL-11): a thread to add, found by its title, the most recent first.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { W } from '../../words';
  import { MOST, split } from './split.svelte';
  import { WSD } from './words-side';

  // Round 28 (item 108, way B): `pop`: the short list under the + in Side by Side's bar, with no head of its own (the
  // + is its head); a Fold's page keeps the head.
  let { onDone, pop = false }: { onDone?: () => void; pop?: boolean } = $props();
  const app = useApp();
  let q = $state('');
  const rows = $derived.by(() => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    return [...app.shells.values()]
      .filter((s) => !s.archived && !split.ids.includes(s.id) && !app.isBot(s.agentId))
      .filter((s) => words.every((w) => (s.title || '').toLowerCase().includes(w) || (app.project(s.projectId)?.name ?? '').toLowerCase().includes(w)))
      .sort((a, b) => b.updatedAt - a.updatedAt)
      .slice(0, 8);
  });
  function add(id: string) {
    if (split.ids.length >= MOST) return app.warn(WSD.sbsFull);
    split.ids = [...split.ids, id];
    onDone?.();
  }
</script>

<section class="sbc sbadd" class:sbpk={pop} aria-label={WSD.addThread}>
  {#if !pop}<div class="sbah"><Icon name="plus" size={15} /><b>{WSD.addThread}</b></div>
  <p class="sbap">{WSD.addThreadText}</p>{/if}
  <!-- svelte-ignore a11y_autofocus -->
  <label class="sbaf"><Icon name="search" size={14} /><input class="bidi" bind:value={q} placeholder={WSD.findThread} aria-label={WSD.findThread} autofocus={pop || split.ids.length > 1} /></label>
  <div class="sbal">
    {#each rows as s (s.id)}
      <button class="sbar k" onclick={() => add(s.id)}>
        <ProjectIcon project={app.project(s.projectId)} size={16} />
        <span class="ell bidi" class:unt={!s.title}>{s.title || W.untitled}</span>
        <!-- R29 (129): the agent's name shrinks with an ellipsis where it is long, inside the row. -->
        <span class="sbaw"><AgentPic agentId={s.agentId} size={13} /><span class="ell">{app.agentName(s.agentId)}</span></span>
      </button>
    {:else}
      <p class="sbap">{WSD.noMore}</p>
    {/each}
  </div>
</section>
