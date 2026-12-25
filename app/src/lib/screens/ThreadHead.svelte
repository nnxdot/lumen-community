<script lang="ts">
  import { fields } from './thread/fields.svelte';
  import { titleChange } from '../motion/preferences.svelte';
  // A thread's head (POLISH.md 15): the project's icon at 36 px, the title at 20 px (22 on a phone), then who works on
  // it (the agent's mark and name, or a bot's face), the model, the project and a state label. It is the first row of
  // the windowed conversation, so it scrolls away with it; while it is in view the top bar's crumb leaves the title
  // out (state/head.svelte.ts).
  import { useApp } from '../state/context';
  import { view } from '../state/head.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import StateLabel from '../ui/StateLabel.svelte';
  import { cometColour } from '../ui/comet';
  import { W, dot, rowLabel } from '../words';
  import { modelWords } from '../model-name';
  import { WC } from '../words-thread';

  let { id, began = false }: { id: string; began?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const bot = $derived(app.isBot(s?.agentId));
  const live = $derived(s?.run === 'working');
  const model = $derived(s ? app.modelName(s.agentId, s.model) : undefined);
  const effort = $derived(s?.effort ? s.effort[0].toUpperCase() + s.effort.slice(1) : undefined);
  const label = $derived.by(() => {
    if (!s) return null;
    if (s.run === 'working') return { kind: 'working' as const, word: undefined };
    const l = rowLabel(s.attention.kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, run: s.run, done: s.done, helpers: s.waitingOn?.agents });
    return l ? { kind: l.kind, word: l.word } : null;
  });
  // Round 18 (lane picker): model and effort as one, "Opus 5.5 High".
  const rest = $derived(dot(fields.model ? modelWords(model, effort) : undefined, fields.project ? project?.name : undefined));

  let el: HTMLElement | undefined = $state();
  $effect(() => {
    const node = el;
    if (!node || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver((es) => {
      for (const x of es) {
        if (x.isIntersecting) view.headIn = id;
        else if (view.headIn === id) view.headIn = null;
      }
    });
    io.observe(node);
    // Nothing is written as the head goes: a page torn down must not wake what reads the view (a closing page's own
    // keys read their thread's id). Each reader compares with its own thread, so a head that went says nothing.
    return () => io.disconnect();
  });
</script>

<div class="thd" bind:this={el} role="group" aria-label={WC.head}>
  {#if fields.project}<ProjectIcon {project} size={36} />{/if}
  <div class="thx">
    <h2 class="ell bidi" use:titleChange={[id, s?.title]} class:unt={!s?.title}>{s?.title || W.untitled}</h2>
    <div class="ths">
      {#if fields.agent}<span class="thw"><AgentPic agentId={s?.agentId} size={16} face="mini" /><span class="ell">{app.agentName(s?.agentId)}</span>{#if bot}<BotLabel />{/if}</span>
      {/if}
      {#if rest}<span class="ell thr">{fields.agent ? ' · ' : ''}{rest}</span>{/if}
      {#if label && (fields.state || s?.run === 'waiting')}
        {#key label.kind}
          <StateLabel kind={label.kind} word={label.word} cls={began && live ? 'lc-fade thl' : 'thl'}>
            {#snippet lead()}{#if live}<i class="thdot wdot" style:--cm={cometColour(s?.agentId, bot)} aria-hidden="true"></i>{/if}{/snippet}
          </StateLabel>
        {/key}
      {/if}
    </div>
  </div>
</div>
