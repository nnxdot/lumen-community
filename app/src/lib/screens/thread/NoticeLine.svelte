<script lang="ts">
  // r12-activity (concept 6): a thread's hint as one centred line. A change says where it came from in grey, an arrow,
  // and where it went in ink, each side with its agent's mark or its access level's icon: "Claude Code → Codex ·
  // GPT-5.6 Sol" (round 17: only what changed), "Opus 5.5 → Sonnet 5.5", "Auto-edit → Full access", "Effort medium → High". Every other kind leads with its icon and
  // keeps its sentence, its detail (a branch, a commit, a pull request) in ink. A notice written before the engine
  // carried the `from` fields says only the new, as it always did. `text` is that sentence (W.notice).
  import type { NoticeEntry } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { ACCESS_LOOK } from '../../ui/AccessChip.svelte';
  import { accessName } from '../../words';
  import { effortName } from '../../words-compose';
  import { NOTICE_ICON, NOTICE_MONO, WH } from '../../words-hints';

  let { e, text, agentId }: { e: NoticeEntry; text: string; agentId?: string } = $props();
  const app = useApp();
  const name = (a: string | undefined) => app.agentName(a);
  const model = (a: string | undefined, m: string | undefined) => (a && m ? (app.modelName(a, m) ?? m) : m);
  // The agent a model or an effort belongs to: the notice's own, else the thread's.
  const who = $derived(e.agentId ?? agentId);
  // A hint of one sentence reads as a label, without its full stop (as drawn); two sentences keep theirs.
  const said = $derived(/\.\s/.test(text) ? text : text.replace(/\.$/, ''));
  // The detail inside the sentence, to set it in ink.
  const parts = $derived.by(() => {
    const d = e.detail;
    const i = d ? said.indexOf(d) : -1;
    // Only a short detail inside a longer sentence: one that is the whole sentence (a budget's words) stays plain.
    return d && i >= 0 && d.length <= 48 && d.length < said.length - 4 ? [said.slice(0, i), d, said.slice(i + d.length)] : null;
  });
</script>

{#snippet arrow()}<Icon name="arrow-right" size={13} class="har" /><span class="vh">{' '}{WH.to}{' '}</span>{/snippet}

<span class="hn" data-k={e.notice}>
  {#if e.notice === 'agent-changed' && e.fromAgentId}
    <!-- Round 17 (Sam's 14): only what changed: the agent it left, and the agent it went to with the model and effort
         it now runs (one line for the switch's notices, thread/switches.ts). -->
    <span class="hf"><AgentIcon agentId={e.fromAgentId} size={14} /><span>{name(e.fromAgentId)}</span></span>
    {@render arrow()}
    <span class="ht"><AgentIcon agentId={e.agentId} size={14} /><span><b>{name(e.agentId)}</b>{#if e.model}<span class="hm">{' · '}{model(e.agentId, e.model)}</span>{/if}{#if e.effort}<span class="hm">{e.model ? ' ' : ' · '}{effortName(e.effort)}</span>{/if}</span></span>
  {:else if e.notice === 'agent-changed'}
    <span class="ht">{WH.switchedTo}{' '}<AgentIcon agentId={e.agentId} size={14} /><b>{name(e.agentId)}</b></span>
  {:else if e.notice === 'model-changed' && e.model}
    <!-- Round 17: the agent stays, so the line names the models only, its mark once, first. -->
    {#if e.fromModel}
      <span class="hf"><AgentIcon agentId={who} size={14} /><span>{model(who, e.fromModel)}</span></span>
      {@render arrow()}
      <span class="ht"><span><b>{model(who, e.model)}</b>{#if e.effort}<span class="hm">{e.model ? ' ' : ' · '}{effortName(e.effort)}</span>{/if}</span></span>
    {:else}
      <span class="ht"><AgentIcon agentId={who} size={14} /><span><b>{model(who, e.model)}</b>{#if e.effort}<span class="hm">{e.model ? ' ' : ' · '}{effortName(e.effort)}</span>{/if}</span></span>
    {/if}
  {:else if e.notice === 'access-changed' && e.access && e.fromAccess && ACCESS_LOOK[e.fromAccess] && ACCESS_LOOK[e.access]}
    {@const f = ACCESS_LOOK[e.fromAccess]}
    {@const t = ACCESS_LOOK[e.access]}
    <span class="hf"><Icon name={f.icon} size={14} class="lvi lv-{f.tone}" />{accessName(e.fromAccess)}</span>
    {@render arrow()}
    <span class="ht"><Icon name={t.icon} size={14} class="lvi lv-{t.tone}" /><b>{accessName(e.access)}</b></span>
    {#if e.applies}<span class="hx"><span class="hd">·{' '}</span>{WH.applies(e.applies, name(who))}</span>{/if}
  {:else if e.notice === 'access-changed' && e.access && ACCESS_LOOK[e.access]}
    <span class="hs"><Icon name={ACCESS_LOOK[e.access].icon} size={14} class="hi lvi lv-{ACCESS_LOOK[e.access].tone}" />{said}</span>
  {:else if e.notice === 'effort-changed' && e.effort}
    <Icon name="sliders-horizontal" size={14} />
    {#if e.fromEffort}
      <span class="hf">{WH.effort(e.fromEffort)}</span>
      {@render arrow()}
      <span class="ht"><b>{effortName(e.effort)}</b></span>
    {:else}
      <span class="ht">{WH.effort(e.effort)}</span>
    {/if}
  {:else}
    <span class="hs">{#if NOTICE_ICON[e.notice]}<Icon name={NOTICE_ICON[e.notice]!} size={14} class="hi{e.notice === 'setup-failed' ? ' bad' : ''}" />{/if}{#if parts}{parts[0]}<b class:mono={NOTICE_MONO.includes(e.notice)}>{parts[1]}</b>{parts[2]}{:else}{said}{/if}</span>
  {/if}
</span>

<style>
  /* One line, centred, 12.5 px; it wraps between its pieces on a narrow screen. */
  .hn {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    column-gap: 7px;
    row-gap: 2px;
    max-width: 100%;
    min-height: 22px;
    font-size: 12.5px;
    color: var(--color-m2);
    vertical-align: middle;
  }
  .hn > :global(.ic) {
    flex: none;
    color: var(--color-m2);
  }
  .hn > :global(.ic.bad) {
    color: var(--color-red);
  }
  .hf,
  .ht {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .hf {
    color: var(--color-m2);
  }
  .ht {
    color: var(--color-m2);
  }
  .ht b,
  .hs b {
    font-weight: 500;
    color: var(--color-tx);
    overflow-wrap: anywhere;
  }
  .hs b.mono {
    font-family: var(--font-mono);
    font-size: 0.92em;
  }
  .hm {
    color: var(--color-m2);
    white-space: nowrap;
  }
  .hn :global(.ic.har) {
    flex: none;
    color: var(--color-m2);
  }
  .hx {
    color: var(--color-m2);
  }
  /* On a phone what follows a change is a line of its own under it, not one that starts with its dot. */
  :global(.ph) .hx {
    flex-basis: 100%;
  }
  :global(.ph) .hd {
    display: none;
  }
  .hs {
    overflow-wrap: anywhere;
  }
  /* A sentence's icon is the first thing in its words, so on a narrow screen it stays beside their first line. */
  .hs :global(.ic.hi) {
    display: inline-block;
    margin-right: 7px;
    vertical-align: -2.5px;
  }
  .hs :global(.ic.hi:not(.lvi)) {
    color: var(--color-m2);
  }
  .hs :global(.ic.hi.bad) {
    color: var(--color-red);
  }
  .vh {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
