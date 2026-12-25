<script lang="ts">
  // r22-reach (docs/REACH.md, drawing card-states): the agents this reply's agent started on her other computers, each
  // a card of its own, and only here (her word: not in that computer's list). The card: the agent's mark, the task,
  // and Open ↗; then one line of its state (Working with a spinner, Finished, Asks to run a command, Failed, Stopped,
  // Offline), the computer, the agent and model, and the time; then, where there is one, its latest step, its last
  // words or why it failed. A request it waits on there can be answered here (passed on to that computer) or there.
  // While that computer is offline the card says its work is kept there. Open shows its thread beside this one.
  import type { AgentEntry, Step, StepRemote } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import { tidyId } from '../../model-name';
  import { age } from '../../time';
  import { WRC } from '../../tools/words-reach-computers';
  import { showSide, sidesOf } from '../side/side.svelte';
  import './reach.css';

  let { e }: { e: AgentEntry } = $props();
  const app = useApp();
  const tid = $derived(app.detail?.id ?? '');
  const cards = $derived(e.steps.filter((s): s is Step & { remote: StepRemote } => s.kind === 'agent' && !!s.remote));
  const ended = (r: StepRemote) => r.state === 'finished' || r.state === 'failed' || r.state === 'stopped';
  /** Offline is the set's own word: that computer is not linked now (nothing is kept to send). */
  const offline = (r: StepRemote) => !ended(r) && app.machines.some((m) => m.id === r.machineId && !m.online);
  const stateOf = (r: StepRemote) => (offline(r) ? 'offline' : r.state);
  const agentName = (r: StepRemote) => app.agentName(r.agentId) || r.agentId;
  const clock = (t: number) => new Date(t).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
  const icon: Record<string, string> = { starting: 'loader-circle', working: 'loader-circle', asks: 'shield-alert', finished: 'check', failed: 'circle-x', stopped: 'circle-pause', offline: 'laptop' };
  let busy = $state<string | null>(null);

  async function answer(r: StepRemote, allow: boolean) {
    const p = r.pending;
    if (!p) return;
    busy = p.id;
    try {
      await app.engine.call('pending.answer', { id: p.id, decision: allow ? 'allow' : 'deny' });
    } catch (err) {
      app.fail(err);
    } finally {
      busy = null;
    }
  }
  function open(r: StepRemote) {
    // Its conversation, passed on from that computer, held while the pane shows it (the pane releases it).
    sidesOf(app).hold(r.threadId);
    showSide(tid, r.threadId);
  }
</script>

{#if cards.length}
  <section class="rcs" aria-label={WRC.startedOn(cards.length)}>
    {#each cards as s (s.id)}
      {@const r = s.remote}
      {@const st = stateOf(r)}
      {@const title = s.detail || s.title || agentName(r)}
      <article class="rc card" data-state={st} aria-label={title}>
        <div class="rch">
          <AgentPic agentId={r.agentId} size={16} />
          <b class="ell" data-tip={title}>{title}</b>
          <button class="rcopen k" aria-label={WRC.openName(title)} onclick={() => open(r)}>{WRC.open}<Icon name="arrow-up-right" size={14} /></button>
        </div>
        <div class="rcm">
          <span class="rcs1 {st}"><Icon name={icon[st]} size={14} class={st === 'working' || st === 'starting' ? 'spin' : ''} />{st === 'asks' && r.pending?.tool !== 'run' && r.pending?.tool ? WRC.asksQuestion : WRC.run[st]}</span>
          <span class="rcwh"><Icon name="laptop" size={14} /><span class="ell bidi">{r.computer}{' · '}{agentName(r)}{#if r.model}{' · '}{tidyId(r.model)}{/if}</span><span class="rct">{' · '}{st === 'offline' ? WRC.since(clock(r.since)) : age(r.at, app.minute)}</span></span>
        </div>
        {#if st === 'offline'}
          <div class="rcl"><Icon name="laptop" size={14} /><span>{WRC.kept(r.computer)}</span></div>
        {:else if st === 'asks' && r.pending}
          <div class="rcl asks"><Icon name="shield-alert" size={14} /><span>{r.pending.tool === 'run' ? WRC.wantsRun('') : ''}<span class:mono={r.pending.tool === 'run'}>{r.pending.what}</span>{' · '}{WRC.answerHere}</span></div>
          <div class="rck">
            <button class="rcy k" aria-disabled={busy === r.pending.id} onclick={() => answer(r, true)}><Icon name="circle-check" size={15} />{WRC.allow}</button>
            <button class="rcn k" aria-disabled={busy === r.pending.id} onclick={() => answer(r, false)}><Icon name="circle-x" size={15} />{WRC.deny}</button>
          </div>
        {:else if st === 'finished' && (s.answer || r.last)}
          <div class="rcl"><Icon name="check" size={14} /><span class="bidi">{s.answer || r.last}</span></div>
        {:else if (st === 'failed' || st === 'stopped') && (s.why || r.last)}
          <div class="rcl"><Icon name="circle-x" size={14} /><span class="bidi">{s.why || r.last}</span></div>
        {:else if r.last}
          <div class="rcl"><Icon name="terminal" size={14} /><span class="mono bidi">{r.last}</span></div>
        {/if}
      </article>
    {/each}
  </section>
{/if}
