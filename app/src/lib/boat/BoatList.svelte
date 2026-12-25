<script lang="ts">
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import BoatHarbor from '../ui/BoatHarbor.svelte';
  import '../ui/icons-proj';
  import { boatOf } from './store.svelte';
  import BoatKeys from './BoatKeys.svelte';
  import BoatUsage from './BoatUsage.svelte';
  import BoatMachine from '../ui/BoatMachine.svelte';
  import BoatActivity from './BoatActivity.svelte';
  import { active, linked } from './activity';
  import { ranFor, stoppedLine } from './lines';
  import { WB, day, stateWord, upFor, usd } from '../words-r26-boat';
  import { W, n0 } from '../words';
  import './boat.css';

  let { onClose, sheet = false }: { onClose: () => void; sheet?: boolean } = $props();
  const app = useApp();
  const st = boatOf(app);
  $effect(() => st.hold());
  const role = $derived(sheet ? undefined : ('menuitem' as const));
  const running = $derived(st.running);
  const stopped = $derived(st.stopped);
  const list = $derived([...running, ...stopped]);
  const uid = $props.id();
  // undefined follows the first running sandbox. null is an explicit collapse.
  let picked = $state<string | null>();
  const expanded = $derived(picked === undefined ? running[0]?.id : picked);
  async function toggle(id: string, button: HTMLButtonElement) {
    picked = expanded === id ? null : id;
    if (sheet || !picked) return;
    await tick();
    // Expanding a row at the bottom should reveal its controls inside the menu.
    button.parentElement?.scrollIntoView({ block: 'nearest' });
  }
  function open(id: string) {
    onClose();
    if (app.layout === 'computer') app.openThread(id);
    else app.pushPage(id, 'thread');
  }
</script>

<div class="bt-list" class:insheet={sheet}>
  <div class="bt-scroll" role={sheet ? undefined : 'menu'} aria-label={WB.name}>
    <div class="bt-horizon">
      <div class="bt-summary">
        <h2>{WB.name}</h2>
        <div class="bt-counts" role="status">
          <i class="bt-dot"></i>{n0(running.length)} running
          <i class="bt-dot off"></i>{n0(stopped.length)} stopped
        </div>
      </div>
      <div class="bt-art"><BoatHarbor /></div>
    </div>
    <div class="bt-rows">
      {#if st.s?.problem}<p class="bt-prob" role="status"><Icon name="circle-alert" size={14} /><span class="bidi">{WB.problem(st.s.problem)}</span></p>{/if}
      {#each list as s, i (s.id)}
        {@const show = expanded === s.id}
        {@const t = linked(s, app.shells)}
        {@const cost = s.dollars === undefined ? '' : usd(s.dollars)}
        {@const status = stateWord(s.state, s.running)}
        {@const time = ranFor(s, app.minute)}
        {@const auto = s.running && s.stopsAt && s.stopsAt > app.minute ? WB.countdown(upFor(s.stopsAt - app.minute)) : ''}
        {@const kept = status === WB.stopped && s.keptUntil && s.keptUntil > app.minute ? WB.disk(day(s.keptUntil)) : ''}
        {@const details = !!(s.running || t || kept || s.vcpu || s.memoryGb || s.size)}
        <div class="bt-r" class:off={!s.running} data-boat={s.id}>
          <button class="bt-rn k inset-row" {role} disabled={!details} aria-disabled={!details || undefined} aria-expanded={details ? show : undefined} aria-controls="{uid}-row-{i}" onclick={(e) => toggle(s.id, e.currentTarget)}>
            <BoatMachine size={s.size} running={s.running} />
            <span class="bt-label">
              <b class="bidi">{s.name}</b>
              <span class="bt-rm"><i class="bt-dot" class:off={!s.running}></i>
                {s.running ? [status, time, t && app.agentName(t.agentId), !show && auto].filter(Boolean).join(' · ') : stoppedLine(s, app.minute).split(' · ')[0]}
              </span>
            </span>
            {#if cost}<span class="bt-price" aria-label="Cost {cost}">{cost}</span>{/if}
            {#if details}<Icon name={show ? 'chevron-up' : 'chevron-down'} size={15} />{/if}
          </button>
          <div id="{uid}-row-{i}" hidden={!show}>
            {#if show}
              <div class="bt-detail">
                {#if s.size || s.vcpu || s.memoryGb}
                  <dl class="bt-hardware">
                    {#if s.size}<div><dt>Size</dt><dd>{s.size[0].toUpperCase() + s.size.slice(1)}</dd></div>{/if}
                    {#if s.vcpu}<div><dt>Compute</dt><dd>{s.vcpu} vCPU</dd></div>{/if}
                    {#if s.memoryGb}<div><dt>Memory</dt><dd>{s.memoryGb} GB</dd></div>{/if}
                  </dl>
                {/if}
                {#if t}
                  <button class="bt-thread k" {role} onclick={() => open(t.id)} aria-label={WB.openThread(t.title || W.untitled)}>
                    <span class="bt-title"><AgentPic agentId={t.agentId} size={16} /><span class="bidi">{t.title || W.untitled}</span><Icon name="arrow-up-right" size={15} /></span>
                    {#if s.running && active(t)}<BoatActivity sb={s} threadId={t.id} />{/if}
                  </button>
                {/if}
                {#if s.running}
                  <div class="bt-actions">
                    {#if auto}<span class="bt-clock"><Icon name="clock" size={15} />{auto}</span>{/if}
                    <BoatKeys sb={s} {role} />
                  </div>
                {:else if kept}
                  <span class="bt-rm">{kept}</span>
                {/if}
              </div>
            {/if}
          </div>
        </div>
      {:else}
        <div class="bt-none"><Icon name="boat" size={18} /><span><b>{WB.none}</b><span>{WB.noneLine}</span></span></div>
      {/each}
    </div>
    <BoatUsage boat={st.s?.problem ? undefined : st.s} {role} {onClose} />
  </div>
</div>
