<script lang="ts">
  // Round 25 (lane draft; drawing r25/draft-thread.html, states 2, 3 and the phone): the drafts at the top of the
  // Inbox and the threads list, under a small Drafts heading, newest first. A draft's row is a thread's row (the same
  // two lines, the same sizes) with its own mark: a dashed circle with the pen. Line one: its first words, then when it
  // was last changed and its agent's mark, faint. Line two: "Draft" and where it would run. Chosen, it opens again as it
  // was left. On its way to the engine it says Starting, and gives way to the thread's own row once that is listed.
  import { useApp } from '../state/context';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import { age } from '../time';
  import { W, dot } from '../words';
  import { WDR } from '../words-r25-draft';
  import { chosenProjects } from '../state/projects-filter';
  import { draftTitle, isSending, shownDrafts, type NewDraft } from '../state/drafts.svelte';
  import './draft.css';

  let { phone = false }: { phone?: boolean } = $props();
  const app = useApp();
  // A project chosen in the list's picker shows its own drafts only; a computer or a tag shows them all.
  const only = $derived.by(() => {
    const f = app.filter;
    if (!f) return null;
    const ids = chosenProjects(f);
    return ids.length ? ids : null;
  });
  const list = $derived(shownDrafts(app, only));
  const open = (d: NewDraft) => app.openDraft(d.key);
  const sel = (d: NewDraft) => app.newOpen && app.newKey === d.key;
  const where = (d: NewDraft) => {
    const p = app.project(d.n.projectId);
    const m = d.n.machineId ? app.machine(d.n.machineId) : undefined;
    return dot(p?.name ?? (m ? m.name : W.noProject), app.agentName(d.n.agentId));
  };
  const title = (d: NewDraft) => draftTitle(d) || WDR.filesOnly(d.atts?.length ?? d.n.attachments?.length ?? 0);
</script>

{#if list.length}
  <div class="drs" class:phone role="group" aria-label={WDR.drafts}>
    <div class="gh drgh"><span class="ell">{WDR.drafts}</span></div>
    {#each list as d (d.key)}
      {@const going = isSending(d.key)}
      {#if phone}
        <div class="prw drw">
          <button class="pr r14 r23 k drf" class:sel={sel(d)} data-draft={d.key} aria-label={WDR.rowLabel(title(d))} aria-current={sel(d) ? 'true' : undefined} onclick={() => open(d)}>
            <span class="rc drc" aria-hidden="true"><Icon name="pencil" size={15} /></span>
            <span class="t"><span class="ell bidi">{title(d)}</span></span>
            <span class="a">{age(d.at, app.minute)}<span class="ragt drag" role="img" aria-label={app.agentName(d.n.agentId)}><AgentPic agentId={d.n.agentId} size={15} face="machine" /></span></span>
            <span class="s ell"><b class="drw-w" class:go={going}>{going ? WDR.starting : WDR.draft}</b>{' '}<span class="rwh">{where(d)}</span></span>
          </button>
        </div>
      {:else}
        <div class="irw drw">
          <button class="ir r10 r23 k drf" class:sel={sel(d)} data-draft={d.key} aria-label={WDR.rowLabel(title(d))} aria-current={sel(d) ? 'true' : undefined} onclick={() => open(d)}>
            <span class="rc drc" aria-hidden="true"><Icon name="pencil" size={13} /></span>
            <span class="t"><span class="ell bidi">{title(d)}</span></span>
            <span class="a">{age(d.at, app.minute)}<span class="ragt drag" role="img" aria-label={app.agentName(d.n.agentId)}><AgentPic agentId={d.n.agentId} size={14} face="machine" /></span></span>
            <span class="s ell"><b class="drw-w" class:go={going}>{going ? WDR.starting : WDR.draft}</b>{' '}<span class="rwh">{where(d)}</span></span>
          </button>
        </div>
      {/if}
    {/each}
  </div>
{/if}
