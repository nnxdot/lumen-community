<script lang="ts">
  import { untrack } from 'svelte';
  // A bot's schedules (BOTS-16, docs/CHANNELS.md): the times it works by itself, each with when, its next run and its
  // switch; a new one with its name, what to do and when: every day or on weekdays at a time, every few hours, or when
  // its webhook is called (its address shown once). They are the person's schedules too, listed in Schedules.
  import type { Access, Bot, ScheduleWhen } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Pick from '../../ui/Pick.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { dayTime, whenWords } from '../../words-schedules';
  import { copy } from './channels.svelte';
  import { WCH } from './words-channels';
  import { WB24 } from '../words-r24-botset';

  import { bots } from '../bots.svelte';
  import { jobGate } from '../overview';
  let { bot, expanded = false }: { bot: Bot; expanded?: boolean } = $props();
  const app = useApp();
  const sc = app.schedules;
  $effect(() => {
    if (sc.list === null) void sc.load();
  });
  const mine = $derived((sc.list ?? []).filter((s) => s.botId === bot.id));
  let making = $state(untrack(() => expanded));
  let testing = $state(false);
  let busy = $state(false);
  const b = bots(app);
  let name = $state('');
  let text = $state('');
  let kind = $state<'daily' | 'weekdays' | 'hours' | 'hook' | 'ci'>('daily');
  const recipes = [
    ['Morning brief','weekdays','08:00','Summarize open decisions and link to the threads that need my attention.'],
    ['Build alerts','ci','08:00','Group related failures, identify the failing test and suggest a way to reproduce it.'],
    ['Pull request review','hook','08:00','Review the pull request referenced by this event. List risks, missing tests and supporting lines.'],
    ['Follow-up draft','weekdays','17:00','Draft a short follow-up task for unresolved items. Keep it in this chat.'],
  ] as const;
  let preset = $state('');
  let simulation = $state('match');
  function selectRecipe(v: string) {
    if (!v) return;
    preset = v;
    [name,kind,time,text] = recipes[Number(v)];
    testing = false;
    simulation = 'match';
  }
  let time = $state('08:00');
  let every = $state(4);
  let shown = $state<{ id: string; url: string } | null>(null);
  const can = $derived(!!name.trim() && !!text.trim() && (kind !== 'hours' || (every >= 1 && every <= 168)) && /^([01]\d|2[0-3]):[0-5]\d$/.test(time));
  const access: Access = $derived(expanded ? 'plan' : bot.access === 'fullAccess' ? 'auto' : bot.access);
  const prediction = $derived.by(() => {
    if (!can) return 'Complete the name, instructions and trigger.';
    if (sc.paused) return 'All schedules paused.';
    const gate = jobGate(bot,b.paused);
    if (gate) return gate;
    if (bot.run === 'working' || bot.run === 'waiting') return 'Bot busy. A scheduled job cannot start now.';
    if (simulation === 'cap') return 'Hourly limit reached. No agent run.';
    if (kind === 'ci' && simulation === 'repeat') return 'A known commit would be skipped by this CI webhook.';
    if (kind === 'ci' && simulation === 'success') return 'Only failed CI runs match this webhook.';
    return whenWords(when()) + ' · ' + bot.name + ' could run at ' + access + ' access.';
  });

  function when(): ScheduleWhen {
    if (kind === 'ci') return { kind: 'ci' };
    if (kind === 'hook') return { kind: 'hook' };
    if (kind === 'hours') return { kind: 'hours', every: Math.round(every), from: app.now };
    return { kind: 'daily', time, ...(kind === 'weekdays' ? { days: [1, 2, 3, 4, 5] } : {}) };
  }
  async function make() {
    if (!can || busy) return;
    busy = true;
    try {
      const r = await app.engine.call('schedule.create', { name: name.trim(), agentId: bot.agentId, botId: bot.id, access, text: text.trim(), when: when() });
      if (r.hookUrl) shown = { id: r.schedule.id, url: r.hookUrl };
      making = testing = false;
      preset = '';
      simulation = 'match';
      name = '';
      text = '';
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    } finally { busy = false; }
  }
  const toggle = (id: string, paused: boolean) => app.engine.call('schedule.pause', { id, paused }).catch((e) => app.warn(String(e)));
</script>

<!-- Round 24 (lane botset): one row in the bot's "Outside Lumen" box, what it has listed under it. -->
<div class="chn-scheds bsubg">
  <div class="b24row chn-head">
    <span class="b24l2"><b>{WB24.schedules}</b><span>{mine.length ? WB24.nSchedules(mine.length, mine.filter((s) => s.on).length) : WB24.none}</span></span>
    {#if !making}<button class="btn out sm k chn-add" onclick={() => (making = true)}><Icon name="plus" size={14} />{WB24.newKey}</button>{/if}
  </div>
  {#each mine as s (s.id)}
    <div class="chn-hook">
      <div class="chn-hookrow">
        <span class="chn-ic" aria-hidden="true"><Icon name={s.when.kind === 'hook' || s.when.kind === 'ci' ? 'link' : 'calendar-clock'} size={15} /></span>
        <span class="chn-txt">
          <b class="ell bidi">{s.name}</b>
          <span class="chn-st t-m ell">{whenWords(s.when)}{#if s.on && s.nextAt} · next {dayTime(s.nextAt, app.minute)}{/if}</span>
        </span>
        <button class="chn-sw k" role="switch" aria-checked={s.on} aria-label={s.name} onclick={() => toggle(s.id, s.on)}><span class="bx"></span></button>
      </div>
      {#if shown?.id === s.id}
        <div class="chn-addr" role="group" aria-label={WCH.hookAddress}>
          <span class="chn-codehd">{WCH.hookAddress}</span>
          <code class="chn-url">{shown.url}</code>
          <span class="snote out">{WCH.hookAddressNote}</span>
          <div class="chn-keys">
            <button class="btn out sm k" onclick={async () => (await copy(shown!.url)) ? app.say(WCH.hookCopied) : app.warn('Copy did not work here')}><Icon name="copy" size={14} />{WCH.hookCopy}</button>
            <button class="btn pri sm k" onclick={() => (shown = null)}>{WCH.hookDone}</button>
          </div>
        </div>
      {/if}
    </div>
  {/each}
  {#if making}
    <div class="chn-form">
      {#if expanded}
        <Pick label="Routine template" pick="routine-template" value={preset} onpick={selectRecipe}
          options={[{value:'',label:'Choose a template',disabled:true}, ...recipes.map(([label],index) => ({value:String(index),label}))]} />
        <small>Plan access · Results in {bot.name}’s chat</small>
      {/if}
      <div class="chn-field"><label class="sl" for="bs-name">{WCH.schedName}</label><input id="bs-name" class="field" maxlength="80" bind:value={name} placeholder={WCH.schedNamePh} /></div>
      <div class="chn-field"><label class="sl" for="bs-text">{WCH.schedText}</label>
      <textarea id="bs-text" class="field area" rows="3" maxlength="20000" bind:value={text} placeholder={WCH.schedTextPh}></textarea></div>
      <div class="opts chn-when" role="radiogroup" aria-label={WCH.schedWhen}>
        {#each ['daily', 'weekdays', 'hours', 'hook', 'ci'] as k (k)}
          <button class="opt k" class:on={kind === k} role="radio" aria-checked={kind === k} onclick={() => { kind = k as typeof kind; simulation = 'match'; }}><span class="r"></span><span><b>{WCH.whenKinds[k]}</b></span></button>
        {/each}
      </div>
      {#if kind === 'daily' || kind === 'weekdays'}
        <div class="srow"><label class="sl" for="bs-time">{WCH.schedTime}</label><input id="bs-time" class="field bsnum" type="time" bind:value={time} /></div>
      {:else if kind === 'hours'}
        <div class="srow"><label class="sl" for="bs-every">{WCH.schedEvery}</label><input id="bs-every" class="field bsnum" type="number" min="1" max="168" bind:value={every} /><span class="bunit">{WCH.schedHours}</span></div>
      {/if}
      {#if kind === 'hook'}<small>Every call can trigger a run. Configure your sender to forward only the events you want.</small>
      {:else if kind === 'ci'}<small>Connect your CI sender to the new webhook. Include the commit SHA to skip repeats.</small>{/if}
      <p class="snote">{WCH.schedNote(bot.name)}</p>
      <button class="lk k" aria-expanded={testing} onclick={() => testing = !testing}>Test without running</button>
      {#if testing}
        <Pick label="Simulated event" pick="routine-test" value={simulation} onpick={v => simulation = v}
          options={[{value:'match',label:'Matching trigger'},{value:'cap',label:'Hourly limit reached'},...(kind === 'ci' ? [{value:'repeat',label:'Repeat commit'},{value:'success',label:'Successful build'}] : [])]}/>
        <p role="status">{prediction}</p>
        <p>{bot.runsHour}/{bot.caps.hour} this hour · {bot.runsDay}/{bot.caps.day} today. This preview checks current limits only.</p>
      {/if}
      <div class="chn-keys"><span class="sp"></span><button class="btn out sm k" onclick={() => (making = false)}>{WCH.hookCancel}</button><button class="btn pri sm k" aria-disabled={!can || busy} onclick={make}>{WCH.schedMake}</button></div>
    </div>
  {/if}
</div>
