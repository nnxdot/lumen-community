<script lang="ts">
  // Round 13 (lumen-next-drawings/r13-bots-spending): a bot's one head. On a computer the bar holds its face, name
  // (round 14, Sam's 20: no "bot" label, and its state as plain coloured words with no box), its state, its agent and model as a quiet key, the call and More keys, and leaves the window's
  // keys their own room (the bar's --inset-right, as every bar under them); the tabs are a strip under the bar with,
  // at its right, the spending guard's meter, or on Settings that every change saves as it is made. On a phone and the
  // open Fold the head is the face at 36 px, the name and state under it, the call and More as round keys, and the
  // tabs as one segmented row under them (the phone had them behind a tap on the name).
  import type { Snippet } from 'svelte';
  import type { Bot } from '../protocol/types';
  import { useApp } from '../state/context';
  import { dragRegion } from '../shell/window.svelte';
  import Icon from '../ui/Icon.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import ListKey from '../screens/ListKey.svelte';
  import VoiceSlot from '../voice/Slot.svelte';
  import BotFace from './BotFace.svelte';
  import { bots, type BotTab } from './bots.svelte';
  import { saveState } from './save.svelte';
  import { WBT } from './words-bots';
  import { WBU } from './words-botsui';
  import { WB13 } from './words-r13';

  let { bot, onback, more, onmore }: { bot: Bot; onback?: () => void; more?: Snippet; onmore?: () => void } = $props();
  const app = useApp();
  const b = bots(app);
  const touch = $derived(app.layout !== 'computer');
  const working = $derived(bot.on && (bot.run === 'working' || bot.run === 'waiting'));
  const machine = $derived(app.machines.find((m) => m.self)?.name);
  const stuckMin = $derived(bot.stuckSince ? Math.max(1, Math.round((app.now - bot.stuckSince) / 60_000)) : 0);
  // What it watches now, counted as the person sees it: the threads still open, or the projects chosen.
  const watched = $derived.by(() => {
    const w = bot.watch;
    if (w.scope === 'all') return WB13.watching([...app.shells.values()].filter((s) => !s.done && !s.archived).length, 'threads');
    if (w.scope === 'projects') return WB13.watching(w.projectIds?.length ?? 0, 'projects');
    if (w.scope === 'threads') return WB13.watching(w.threadIds?.length ?? 0, 'threads');
    return WB13.watchesNothing;
  });
  // Its state in one label: what it does now, or what it watches; off and paused are plain.
  const state = $derived.by(() => {
    if (!bot.on) return { t: WBU.off, tone: 'off' };
    if (b.paused) return { t: WBT.paused.split('.')[0], tone: 'off' };
    if (bot.secret) return { t: WBU.asksSecret(bot.secret.name), tone: 'amber' };
    if (bot.pendingId) return { t: WBU.waiting, tone: 'amber' };
    if (bot.stuckSince && working) return { t: WBU.stuck(stuckMin), tone: 'amber' };
    if (working) return { t: [WBU.working, WBU.where(machine)].filter(Boolean).join(' · '), tone: 'work' };
    return { t: watched, tone: bot.watch.scope === 'none' ? 'off' : 'on' };
  });
  const agentName = $derived(app.agentName(bot.agentId));
  const model = $derived(bot.model ? app.modelName(bot.agentId, bot.model) : '');
  const effort = $derived(bot.effort ? bot.effort[0].toUpperCase() + bot.effort.slice(1) : '');
  // Activity's count: what it told the person today, once its activity is read.
  const told = $derived.by(() => {
    const start = new Date(app.now).setHours(0, 0, 0, 0);
    return (b.activity.get(bot.id) ?? []).filter((a) => a.what === 'told' && a.at >= start).length;
  });
  const TABS: [BotTab, string, string][] = [
    ['chat', WBU.chat, 'message-square'],
    ['activity', WBU.activity, 'list-checks'],
    ['memory', 'Memory', 'bookmark'],
    ['settings', WBU.settings, 'sliders-horizontal'],
  ];
  const guardPct = $derived(Math.min(100, (bot.runsHour / Math.max(1, bot.caps.hour)) * 100));
  function runsOn() {
    b.open(bot.id, 'settings');
    b.focus = 'runs';
  }
  function tabKeys(e: KeyboardEvent) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    e.preventDefault();
    const i = TABS.findIndex((x) => x[0] === b.tab);
    const next = TABS[(i + (e.key === 'ArrowRight' ? 1 : TABS.length - 1)) % TABS.length][0];
    b.open(bot.id, next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-tab=${next}]`)?.focus();
  }
</script>

{#snippet tabs(seg: boolean)}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div class={seg ? 'seg3 full btabseg' : 'btabl'} role="tablist" aria-label={WB13.tabs} onkeydown={tabKeys}>
    {#each TABS as [id, label, icon] (id)}
      <button class="k btab" data-tab={id} class:on={b.tab === id} role="tab" aria-selected={b.tab === id} tabindex={b.tab === id ? 0 : -1} onclick={() => b.open(bot.id, id)}>
        {#if !seg}<Icon name={icon} size={14} />{/if}{label}{#if id === 'activity' && told}<span class="btct num" aria-label={WB13.toldToday(told)}>{told}</span>{/if}
      </button>
    {/each}
  </div>
{/snippet}

{#if touch}
  <div class="pnav bhp" class:bhfold={!onback}>
    <div class="rowx">
      {#if onback}<button class="rb k clear" aria-label={WBT.back} onclick={onback}><Icon name="chevron-left" size={20} /></button>{/if}
      <span class="bhface big"><BotFace {bot} size="big" px={36} live={working && !bot.stuckSince} /><span class="bdot" class:off={!bot.on} aria-hidden="true"></span></span>
      <span class="bhname">
        <span class="bhn"><b class="ell bidi">{bot.name}</b></span>
        <span class="bhs t-{state.tone} ell">{#if state.tone === 'on'}<i class="bsd" aria-hidden="true"></i>{/if}{state.t}</span>
      </span>
      <VoiceSlot part="callkey" {bot} round />
      <button class="rb k" aria-label={WBU.more} onclick={onmore}><Icon name="ellipsis" size={19} /></button>
    </div>
    <div class="bhtabs">{@render tabs(true)}</div>
  </div>
{:else}
  <div class="dh bth bhead lsk" data-tauri-drag-region={dragRegion}>
    <ListKey />
    <span class="bhface"><BotFace {bot} size="conv" live={working && !bot.stuckSince} /><span class="bdot" class:off={!bot.on} aria-hidden="true"></span></span>
    <span class="bhname row"><b class="ell bidi">{bot.name}</b></span>
    <span class="bslab t-{state.tone}"><i aria-hidden="true"></i><span class="ell">{state.t}</span></span>
    <span class="sp" data-tauri-drag-region={dragRegion}></span>
    <button class="k bqk" aria-label={WB13.agentChip(agentName)} data-tip={WB13.agentChip(agentName)} onclick={runsOn}>
      <AgentIcon agentId={bot.agentId} size={15} /><b class="ell">{agentName}</b>{#if model}<span class="ell bqm">· {model}{#if effort} · {effort}{/if}</span>{/if}<Icon name="chevron-down" size={13} />
    </button>
    <VoiceSlot part="callkey" {bot} />
    {@render more?.()}
  </div>
  <div class="btabs">
    {@render tabs(false)}
    <span class="sp"></span>
    {#if b.tab === 'settings'}
      <span class="bsaved" class:bad={saveState.bad} role="status">
        {#if saveState.bad}<Icon name="circle-alert" size={13} />{WB13.notSaved}{:else if saveState.saving}{WB13.saving}{:else}<Icon name="check" size={13} />{WB13.savesAsMade}{/if}
      </span>
    {:else}
      <span class="bguard" data-tip={WB13.guardTip}><Icon name="zap" size={13} /><span class="num">{WB13.runsHour(bot.runsHour, bot.caps.hour)}</span><i class="bgm" aria-hidden="true"><b style:transform="scaleX({guardPct / 100})"></b></i></span>
    {/if}
  </div>
{/if}
