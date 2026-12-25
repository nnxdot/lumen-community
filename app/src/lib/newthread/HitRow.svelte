<script lang="ts">
  // One thread a search found, on a computer (round 9, polish10-computer p5): its project's icon, its title and its
  // state's label, how long ago; under it the line where the words were said, marked, with who said it. A thread found
  // by its title says its agent and project there instead.
  import { useApp } from '../state/context';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import StateLabel from '../ui/StateLabel.svelte';
  import { W, rowLabel } from '../words';
  import { WN } from '../words-newthread';
  import { age } from '../time';
  import { marked } from './mark';
  import type { SearchHit } from '../protocol/types';

  let { id, hit, words }: { id: string; hit?: SearchHit; words: string[] } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const lab = $derived(s ? rowLabel(s.attention.kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, files: s.change?.files, run: s.run, done: s.done, helpers: s.waitingOn?.agents }) : null);
  const said = $derived(hit?.entryId ? hit : undefined);
  const who = $derived(said?.saidBy === 'user' ? WN.you : said?.saidBy === 'agent' ? app.agentName(said.agentId ?? s?.agentId) : '');
  const title = $derived(s?.title || hit?.title || '');
</script>

{#if s}
  <span class="hr1">
    <ProjectIcon {project} size={16} />
    <span class="ell bidi ht" class:unt={!title}>{#if title}{#each marked(title, words) as m, i (i)}{#if m.on}<mark class="nhm">{m.t}</mark>{:else}{m.t}{/if}{/each}{:else}{W.untitled}{/if}</span>
    {#if lab}<StateLabel kind={lab.kind} word={lab.word} />{/if}
    <span class="sp"></span>
    <span class="hat">{age(said?.at ?? s.updatedAt, app.minute)}</span>
  </span>
  <span class="hr2">
    {#if said}
      {#if said.saidBy === 'user'}<Icon name="user" size={13} />{:else if said.saidBy === 'agent'}<AgentPic agentId={said.agentId ?? s.agentId} size={13} />{/if}
      <span class="ell bidi">{#if who}<span class="hwho">{who}:</span>{' '}{/if}{#each marked(said.snippet, words) as m, i (i)}{#if m.on}<mark class="nhm">{m.t}</mark>{:else}{m.t}{/if}{/each}</span>
    {:else}
      <AgentPic agentId={s.agentId} size={13} />
      <span class="ell bidi">{[app.agentName(s.agentId), project?.name].filter(Boolean).join(' · ')}</span>
    {/if}
  </span>
{/if}
