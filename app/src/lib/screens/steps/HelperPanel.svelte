<script lang="ts">
  import { Popover } from 'bits-ui';
  import type { Step } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { duration } from '../../time';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import Face from '../../ui/Face.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Shim from '../../ui/Shim.svelte';
  import { cometColour } from '../../ui/comet';
  import { WS } from '../../words-steps';
  import { WR24 } from '../../words-r24-reply';
  import { showSide, sidesOf } from '../side/side.svelte';
  import { WRC } from '../../tools/words-reach-computers';
  import { WSD } from '../side/words-side';
  import { spawned } from './spawned.svelte';
  import { jobOf, panelActivity, saidOf, stripTally } from './strip';
  import { worked } from './subagents';
  import { WSP } from './words-spawn';

  let { id, phone, active, steps, inlineClose }: { inlineClose?: () => void; id: string; phone: boolean; active: Step[]; steps: Step[] } = $props();
  const app = useApp();
  const shell = $derived(app.shells.get(id));
  const agent = $derived(shell?.agentId);
  const bot = $derived(app.isBot(agent));
  const face = $derived(app.face(agent));
  const waiting = $derived({ agents: active.length, since: Math.min(...active.map(s => s.startedAt)) });
  const words = $derived(WS.pill(app.agentName(agent), waiting, false));
  const elapsed = $derived(duration(Math.max(0, app.now - waiting.since)).replace(/\.\ds$/, 's'));
  let open = $state(false);
  const visible = $derived(!!inlineClose || open);
  let expanded = $state<string | null>(null);
  const lumen = spawned(app, () => visible ? active : []);
  const rows = $derived(visible ? active.map((step) => ({
    step, kids: step.thread ? lumen.kids(step.thread) : steps.filter((k) => k.parent === step.id),
  })) : []);
  function activity(row: { step: Step; kids: Step[] }) {
    const s = row.step;
    if (s.remote) {
      const r = s.remote;
      const offline = r.state === 'offline' || app.machines.some(m => m.id === r.machineId && !m.online);
      const status = offline ? WRC.run.offline : r.pending?.what || r.last || WRC.run[r.state];
      return [r.computer, app.agentName(r.agentId), status].filter(Boolean).join(' · ');
    }
    const words = panelActivity(row, waits(s) ? lumen.asks(s.thread!) : undefined,
      s.thread ? steers.get(s.thread) : undefined, s.thread ? lumen.reply(s.thread) : undefined);
    return words === WR24.starting && app.now - s.startedAt > 5000 ? 'Waiting for activity…' : words;
  }
  const steers = $derived.by(() => {
    const latest = new Map<string, Step>();
    if (!visible || app.detail?.id !== id) return latest;
    const needed = new Set(active.flatMap(s => s.thread ? [s.thread] : []));
    const entries = app.detail.entries;
    for (let i = entries.length - 1; i >= 0 && needed.size; i--) {
      const e = entries[i];
      if (e.type !== 'agent') continue;
      for (let j = e.steps.length - 1; j >= 0; j--) {
        const step = e.steps[j];
        if (step.told && needed.delete(step.told)) latest.set(step.told, step);
        if (step.kind === 'agent' && step.thread) needed.delete(step.thread);
      }
    }
    return latest;
  });
  const waits = (s: Step) => s.remote ? s.remote.state === 'asks' : !!s.thread && lumen.waits(s.thread);
  const tally = $derived(stripTally(rows, waits));

  function select(step: Step) {
    const thread = step.remote?.threadId ?? step.thread;
    if (thread) {
      open = false;
      inlineClose?.();
      if (step.remote) sidesOf(app).hold(thread);
      showSide(id, thread);
    } else {
      // Provider-native subagents have steps in this reply and no side thread.
      expanded = expanded === step.id ? null : step.id;
    }
  }
</script>

{#snippet contents()}
  <div class="heading">
    <b>{WSP.panel}</b><span class="count">{WR24.states(tally)}</span>
    {#if inlineClose}
      {#if phone}<button class="ib k" aria-label={WSD.close} onclick={inlineClose}><Icon name="x" size={16} /></button>{/if}
    {:else}
      <Popover.Close class="ib k" aria-label={WSD.close}><Icon name="x" size={16} /></Popover.Close>
    {/if}
  </div>
  <div class="agents">
    {#each rows as row (row.step.id)}
      {@const s = row.step}
      {@const job = jobOf(s)}
      {@const thread = s.remote?.threadId ?? s.thread}
      {@const more = !thread && expanded === s.id}
      {@const said = activity(row)}
      <div class="agent" class:more>
        <button class="entry k" title={said} data-helper={thread} aria-label={thread ? WSP.openThread(job) + ". " + said : undefined}
          aria-expanded={thread ? undefined : more} onclick={() => select(s)}>
          {#if waits(s)}<Icon name="bell" size={15} />{:else}<span class="activity-ring"></span>{/if}
          <span class="job"><strong class="ell bidi">{job}</strong><span class="ell bidi">{said}</span></span>
          <span class="num">{duration(worked(s, app.now)).replace(/\.\ds$/, 's')}</span>
          <Icon name={more ? 'chevron-down' : 'chevron-right'} size={14} />
        </button>
        {#if more}
          <div class="recent">
            {#each row.kids.slice(-4) as kid}
              <div class="line"><Icon name={kid.state === 'ok' ? 'check' : 'minus'} size={13} /><span class="ell">{saidOf({ step: s, kids: [kid] })}</span></div>
            {:else}
              {WR24.noSteps}
            {/each}
          </div>
        {/if}
      </div>
    {/each}
  </div>
{/snippet}

{#if inlineClose}
  <section class="helper-panel live-helpers" aria-label={WSP.panel}>
    {@render contents()}
  </section>
{:else}
<Popover.Root bind:open onOpenChange={(v) => { if (!v) expanded = null; }}>
  {#if phone}
    <Popover.Trigger class="wline k helper-count" aria-label={[words, elapsed].filter(Boolean).join(', ')}>
      <span class="wldot wdot" style:--cm={cometColour(agent, bot)} aria-hidden="true"></span>
      <span class="ell">{WS.pillShort(waiting, false)}</span>{#if elapsed}<span class="wlt num">· {elapsed}</span>{/if}
    </Popover.Trigger>
  {:else}
    <div class="wpl" style:max-width="62%">
      <Popover.Trigger class="wpb k helper-count" aria-label={[words, elapsed].filter(Boolean).join(', ')}>
        <span class="wmk" aria-hidden="true">{#if bot}<Face size="who" mark={face.mark} colour={face.colour} />{:else}<AgentIcon agentId={agent} size={13} />{/if}</span>
        <Shim text={words ?? ''} cls="ww ell" />{#if elapsed}<span class="wtm">{elapsed}</span>{/if}
      </Popover.Trigger>
    </div>
  {/if}
  <Popover.Portal>
    <Popover.Content class="pop helper-panel" aria-label={WSP.panel} side="bottom" align="center" sideOffset={12} collisionPadding={10}>
      {@render contents()}
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>
{/if}

<style>
  :global(.helper-count.k:focus-visible) {
    outline: 2px solid color-mix(in srgb, var(--color-green) 30%, transparent);
    outline-offset: 3px;
    border-radius: var(--radius-pill);
  }
  :global(.ph .wline.helper-count.k[aria-expanded="true"]) { background: transparent; }
  :global(.pop.helper-panel) {
    width: min(392px, 94vw);
    max-width: calc(100vw - 20px);
    padding: 6px;
    border-radius: var(--radius-16);
    color: var(--color-tx);
  }
  .live-helpers {
    margin: 10px 8px 0;
    padding-top: 6px;
    border-top: 1px solid color-mix(in srgb, currentColor 18%, transparent);
  }
  .live-helpers .heading { font-size: 12px; padding: 0 6px 4px; flex-wrap: wrap; }
  .live-helpers .heading .ib { width: 44px; height: 44px; }
  .live-helpers .agents { max-height: min(36dvh, 210px); }
  .live-helpers .entry { padding: 8px 6px; }
  .live-helpers .activity-ring { flex: none; }
  .live-helpers .num { white-space: nowrap; }
  .heading, .entry, .line {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .heading { padding: 4px 6px 7px 10px; font-size: 14px; }
  .count {
    margin-right: auto;
    font-size: 12px;
    font-weight: 600;
    background: color-mix(in srgb, var(--color-green) 12%, transparent);
    color: var(--color-green);
    padding: 3px 8px;
    border-radius: var(--radius-pill);
  }
  .agents {
    max-height: min(55dvh, var(--bits-popover-content-available-height, 80dvh) - 64px);
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .agent { border-radius: var(--radius-10); }
  .agent + .agent { margin-top: 3px; }
  .entry:focus-visible { outline: 2px solid var(--color-acc); outline-offset: -2px; }
  .agent.more, .agent:hover { background: var(--color-key-soft-hov); }
  .entry {
    width: 100%;
    padding: 11px 10px;
    text-align: start;
    font-size: 12.5px;
    color: var(--color-m1);
    border-radius: inherit;
  }
  .activity-ring {
    width: 14px;
    height: 14px;
    border: 2px solid color-mix(in srgb, var(--color-green) 22%, transparent);
    border-top-color: var(--color-green);
    border-left-color: var(--color-green);
    border-radius: var(--radius-pill);
  }
  @media (prefers-reduced-motion: no-preference) {
    :global(html:not([data-effects='off']):not([data-covered])) .activity-ring {
      animation: working-helper 1.4s linear infinite;
    }
  }
  @keyframes working-helper { to { transform: rotate(360deg); } }
  .job { flex: 1; min-width: 0; display: grid; gap: 4px; }
  strong { font-size: 14px; font-weight: 550; color: var(--color-tx); }
  .recent { padding: 0 10px 10px 32px; font-size: 12px; color: var(--color-m1); }
  .line { min-height: 22px; }
  .line :global(.ic) { color: var(--color-green); }
</style>
