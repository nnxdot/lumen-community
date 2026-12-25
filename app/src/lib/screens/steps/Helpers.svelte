<script lang="ts">
  // Round 24 (lane reply, Sam's 15): a turn's sub-agents as a small strip, design B of drawings/subagent-card.html
  // (she picked B). The head says how many and how each stands ("1 done · 1 working · 1 failed"), a segment for each
  // and one time. One line per helper: its state, its agent's mark, its job, then its answer or what it does now, cut
  // to the line, and its time. Tapped open: "Asked: <the job in full>", the answer once in full, its steps folded
  // ("Thought for 1s") and Open (a helper Lumen started, `spawn_agent`, which has a side thread); open, the line names
  // the agent, its model and effort where the step or its side thread says them. No box inside the strip, the answer
  // never twice, one time per line. The same strip in the thread, on a phone and on the Fold. Times are the app's one
  // clock (app.now), which ticks only while an agent works.
  import { replyText } from './reply-text';
  import type { AgentEntry, Step } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { stepsCss, useStepsCss } from './css.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { duration } from '../../time';
  import Steps from '../Steps.svelte';
  import { cleanHandBack, toolName } from './stepline';
  import { WSL } from '../../words-stepline';
  import { helperName } from '../../words-steps';
  import { blockTime, subAgents, worked, type SubAgent } from './subagents';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { spawned } from './spawned.svelte';
  import { WSP } from './words-spawn';
  import { WR24 } from '../../words-r24-reply';
  import { modelWords } from '../../model-name';
  import { answerOf, foldWords, jobOf, saidOf, stripTally, toneOf, type Tone } from './strip';
  import './spawn.css';
  import { WS27 } from '../../words-r27-steer';

  let { e, live }: { e: AgentEntry; live: boolean } = $props();
  const app = useApp();
  useStepsCss();
  // r19-spawn: a helper Lumen started (`spawn_agent`, its step's `thread`) brings its steps from its side thread, held
  // while this strip shows.
  const lumen = spawned(app, () => e.steps);
  const agents = $derived(subAgents(e.steps).map((a) => (a.step.thread ? { ...a, kids: lumen.kids(a.step.thread) } : a)));
  const waits = (s: Step) => !!s.thread && lumen.waits(s.thread);
  const t = $derived(stripTally(agents, waits));
  const states = $derived(WR24.states(t));
  const time = (ms: number) => duration(ms).replace(/\.\ds$/, 's');
  // Lines opened by the person (one that waits for her is open until she closes it, so Answer shows), and each one's
  // steps opened under it.
  let collapsed = $state(false);
  let opened = $state<Record<string, boolean>>({});
  let stepsOpen = $state<Record<string, boolean>>({});
  const ICON: Record<Tone, [string, string]> = { run: ['loader-circle', 'run'], ok: ['circle-check', 'ok'], bad: ['circle-x', 'bad'], stop: ['circle-pause', 'dim'], asks: ['bell', 'asks'] };
  /** The agent it ran on: a helper Lumen started is its own agent; the agent's own sub-agent is that agent. */
  const agentOf = (s: Step) => (s.thread ? (lumen.agent(s.thread) ?? e.agentId) : e.agentId);
  /** Open, the line names who did it: agent (or its type), model and effort where they are known. */
  function who(s: Step): string {
    if (s.thread) {
      const a = lumen.agent(s.thread);
      const m = lumen.model(s.thread);
      return [app.agentName(a ?? e.agentId), modelWords(m ? app.modelName(a ?? e.agentId, m) : undefined, lumen.effort(s.thread))].filter(Boolean).join(' · ');
    }
    // The agent's own sub-agent carries its type ("Explore") and no model: the reply's agent and its type.
    const name = helperName(s);
    return [app.agentName(e.agentId), name !== app.agentName(e.agentId) ? name : ''].filter(Boolean).join(' · ');
  }
  function usedLine(s: Step): string {
    const c = cleanHandBack(s.answer);
    const u = { tokens: s.used?.tokens ?? c.tokens, toolUses: s.used?.toolUses ?? c.toolUses, tools: s.used?.tools?.length ? s.used.tools : c.tools };
    const parts: string[] = [];
    if (u.tokens !== undefined) parts.push(WSL.tokens(u.tokens));
    if (u.toolUses !== undefined) parts.push(WSL.toolUses(u.toolUses));
    if (u.tools.length) parts.push(WSL.usedTools([...new Set(u.tools.map(toolName))].join(', ')));
    return parts.join(' · ');
  }
  const asksOf = (s: Step) => (waits(s) ? lumen.asks(s.thread!) : undefined);
  // r27-steer (Sam's 98): what the agent told a helper while it worked (`steer_helper`), a quiet line under it.
  const toldOf = (id: string) => e.steps.filter((x) => x.told && x.parent === id);
  const kidsOpen = (a: SubAgent) => stepsOpen[a.step.id] ?? (a.step.state === 'running' && !!a.step.thread);
</script>

{#if agents.length && stepsCss.ready}
  <section class="hb sa" class:collapsed aria-label={`${WR24.count(agents.length)}, ${states}`}>
    <button class="hh k" type="button" class:many={!collapsed && agents.length > 10}
      aria-expanded={!collapsed} aria-label={(collapsed ? 'Expand ' : 'Collapse ') + WR24.count(agents.length) + ', ' + states}
      onclick={() => collapsed = !collapsed}>
      {#if collapsed}<Icon name={t.waits ? 'bell' : t.working ? 'loader-circle' : t.failed ? 'circle-x' : 'git-fork'} size={14} />{/if}
      <b>{WR24.count(agents.length)}</b>
      <span class="hs" class:waiting={!!t.waits}>{collapsed && t.waits ? t.waits + ' waiting for you' : states}</span>
      <span class="hsp"></span>
      {#if agents.length > 1 && !collapsed}
        <span class="hseg" aria-hidden="true">
          {#each agents as a (a.step.id)}<i class="s-{toneOf(a.step, waits(a.step))}" class:on={live}></i>{/each}
        </span>
      {/if}
      <span class="tm">{time(blockTime(agents, app.now))}</span>
      <Icon name={collapsed ? 'chevron-right' : 'chevron-down'} size={14} />
    </button>
    {#if !collapsed}
    {#each agents as a (a.step.id)}
      {@const s = a.step}
      {@const tone = toneOf(s, waits(s))}
      {@const [ic, cls] = ICON[tone]}
      {@const open = opened[s.id] ?? tone === 'asks'}
      {@const job = jobOf(s)}
      {@const said = saidOf(a, asksOf(s))}
      {@const answer = s.state !== 'running' ? answerOf(s) : ''}
      <div class="ha" class:open data-helper={s.thread} data-tone={tone}>
        <button class="hab k" aria-expanded={open} aria-label={open ? WR24.closeName(job) : `${job}. ${said}. ${time(worked(s, app.now))}`} onclick={() => (opened = { ...opened, [s.id]: !open })}>
          <Icon name={ic} size={15} class={cls} />
          <span class="lhp"><AgentPic agentId={agentOf(s)} size={15} /></span>
          {#if open}
            <span class="hl"><span class="hj">{who(s)}</span></span>
          {:else}
            <span class="hl" class:asks={tone === 'asks'}><span class="hj">{job}</span>{#if said && (!s.resultAt || s.state === 'running')}<span class="hr">{' · '}{said}</span>{/if}</span>
          {/if}
          <span class="tm">{time(worked(s, app.now))}</span>
          <Icon name="chevron-right" size={14} class="hch" />
        </button>
        {#each toldOf(s.id) as tl (tl.id)}
          <p class="htold" aria-label={WS27.toldName(tl.title ?? job, tl.detail ?? '')}><Icon name="send" size={12} /><span class="htw"><b>{WS27.told(tl.title ?? job)}</b> {tl.detail}</span></p>
        {/each}
        {#if open}
          <div class="hd">
            <p class="hask">{WR24.asked(job)}</p>
            {#if answer}
              <div class="hans" class:bad={s.state === 'failed'}><Markdown thread={s.remote ? undefined : s.thread} text={replyText(answer)} /></div>
            {:else if s.state === 'stopped' && s.why}
              <p class="hwhy">{s.why}</p>
            {:else if s.state === 'failed' && s.why}
              <p class="hwhy bad">{s.why}</p>
            {:else if tone === 'asks'}
              <p class="hwhy asks">{said}</p>
            {/if}
            {#if s.state !== 'running' && usedLine(s)}<p class="hused" aria-label={WSL.usage}>{usedLine(s)}</p>{/if}
            <div class="hft">
              {#if a.kids.length}
                {@const ko = kidsOpen(a)}
                <button class="hfold k" aria-expanded={ko} onclick={() => (stepsOpen = { ...stepsOpen, [s.id]: !ko })}><Icon name="chevron-right" size={13} />{foldWords(a.kids)}</button>
              {:else}
                <span class="hmore">{WR24.noSteps}</span>
              {/if}
              <span class="hsp"></span>
              {#if s.thread}
                {@const hid = s.thread}
                <button class="lhb k" onclick={() => lumen.open(hid)}><Icon name={tone === 'asks' ? 'bell' : 'arrow-up-right'} size={14} />{tone === 'asks' ? WSP.answer : WR24.open}</button>
                {#if s.state === 'running' || lumen.working(hid)}<button class="lhb k" aria-label={WSP.stopName(job)} onclick={() => lumen.stop(hid)}><Icon name="square" size={13} />{WR24.stop}</button>{/if}
              {/if}
            </div>
            {#if a.kids.length && kidsOpen(a)}
              <!-- r17-subagents: its steps drawn by the thread's own list, so the two never drift apart. -->
              <div class="hks"><Steps steps={a.kids} {live} /></div>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
    {/if}
  </section>
{/if}
