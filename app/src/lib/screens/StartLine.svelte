<script lang="ts">
  // r18-speed: a working reply's live line until its first words, so the turn reads alive from the moment it is sent:
  // "Starting Antigravity…" while nothing has come, "Thinking…" (or the step it runs) once the agent says so. Before
  // it, such a reply showed only a muted "working" after the agent's name: the reply's summary (and with it the steps
  // list) is drawn only for steps it counts, so a long think or a tool of the agent's own (Antigravity's) showed
  // nothing at all. Its time is the app's one clock; it adds no timer.
  // r18-live (Sam: "that Starting OpenCode could look nicer"): one quiet line in the thread's own type, the agent's
  // mark breathing softly (opacity only; still under reduced motion and Effects: Off; under Phosphor no breathing, the
  // line dissolves in), then the words, and the time as a small muted count only from 3 s. Without `e` it stands for
  // a reply whose entry hasn't come yet (Conversation's start row, Sam's 09: Antigravity working, nothing under her
  // message): the agent and the turn's start from the thread's shell.
  import type { AgentEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import { duration } from '../time';
  import { thoughtLine } from './steps/thought';
  import { stepWords } from '../words';
  import { WSP } from '../words-speed';
  import Daybreak from '../ui/Daybreak.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';

  let { e, agentId, model, at, compacting = false }: { compacting?: boolean; e?: AgentEntry; agentId?: string; model?: string; at?: number } = $props();
  const app = useApp();
  const who = $derived(e?.agentId ?? agentId ?? '');
  const from = $derived(e?.at ?? at ?? app.now);
  const words = $derived.by(() => {
    if (compacting) return WSP.compacting;
    const steps = e?.steps ?? [];
    for (let k = steps.length - 1; k >= 0; k--) {
      const st = steps[k];
      if (st.state !== 'running') continue;
      if (st.kind === 'think') return st.title ? thoughtLine(st).verb : WSP.thinking;
      const w = stepWords(st);
      return `${w.verb}${w.obj ? ' ' + w.obj : ''}…`;
    }
    return steps.length || goesOn ? WSP.working : WSP.starting(app.agentName(who));
  });
  // r27 (merging lane steer): a reply that goes on after her words were steered into it is already under way, so
  // its line says Working…, never Starting Claude Code…: the agent entry before this one (or before the stand-in at
  // the thread's end) ended where her words went in.
  const goesOn = $derived.by(() => {
    const list = app.detail?.entries ?? [];
    // Without `e` (the stand-in before the reply's entry comes) it is read from the end of the thread.
    const i = e ? list.findIndex((x) => x.id === e.id) : list.length;
    for (let k = i - 1; k >= 0; k--) {
      const x = list[k];
      if (x.type === 'agent') return !!x.goesOn;
      if (x.type !== 'user') return false;
      if (x.steered) return true;
    }
    return false;
  });
  const since = $derived(app.now - from >= 3000 ? duration(app.now - from).replace(/\.\ds$/, 's') : '');
</script>

<p class="stl0" role="status" data-start-line><span class="stm" aria-hidden="true"><AgentIcon agentId={who} size={14} /></span><span class="stw">{words}</span>{#if !e}<Daybreak {model} compact />{/if}{#if since && !compacting}<span class="stt">{since}</span>{/if}</p>

<style>
  .stl0 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 4px 0 0;
    font-size: 13px;
    line-height: 1.5;
    color: var(--color-m1);
    min-width: 0;
  }
  .stw {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .stm {
    display: inline-flex;
    flex: none;
    width: 14px;
    height: 14px;
    animation: stl-breathe 1.8s ease-in-out infinite;
  }
  .stt {
    flex: none;
    font-size: 12px;
    color: var(--color-m2);
    font-variant-numeric: tabular-nums;
  }
  @keyframes stl-breathe {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.4;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .stm {
      animation: none;
    }
  }
  :global(:root[data-effects='off']) .stm {
    animation: none;
  }
  /* Phosphor: no breathing; the line comes in through the Bayer dissolve, as its sheets and toasts do. */
  :global(:root[data-look-motion='dissolve']) .stm {
    animation: none;
  }
  :global(:root[data-look-motion='dissolve']) .stl0 {
    animation: phos-dissolve 200ms linear both;
  }
  @media (prefers-reduced-motion: reduce) {
    :global(:root[data-look-motion='dissolve']) .stl0 {
      animation: none;
    }
  }
</style>
