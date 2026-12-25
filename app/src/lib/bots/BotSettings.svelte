<script lang="ts">
  import DaybreakSwitch from '../ui/DaybreakSwitch.svelte';
  import { choices, plainName, program, programs } from '../daybreak';
  // A bot's Settings on one short page (round 24, lane botset; Sam: the round 13 page was "ugly and a waste of
  // space"; drawing r24/drawings/bot-settings.html). One row per setting with its control on the same line, no left
  // column of explanations: a group's note is in its heading, a row's one-line note under its name where it needs one.
  // At the top the identity strip: face, name, colour dots, Picture, the on switch and what it does now. Every change
  // still saves as it is made (a switch at once, a field a moment after the last key); a value the engine would
  // refuse is said beside its field and not sent. Full access is still a held step with its warning, shown only while
  // it is chosen. One column of the same width on a computer, a phone and the Fold. New bot is NewBot.svelte.
  import './r24-botset.css';
  import { onDestroy, onMount } from 'svelte';
  import type { Access, Bot, BotPut, BotTalk as Talk, BotWatch, WatchScope } from '../protocol/types';
  import { ACCESS_LEVELS, BOT_TALK } from '../protocol/types';
  import VoiceSlot from '../voice/Slot.svelte';
  import BotLumen from '../tools/BotLumen.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import AccessChip from '../ui/AccessChip.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { initials } from '../faces';
  import { attach, work } from '../state/work.svelte';
  import BotFace from './BotFace.svelte';
  import { bots } from './bots.svelte';
  import ExpressionPicker from './ExpressionPicker.svelte';
  import { FACE_COLOURS, tint } from './palette';
  import { saveState } from './save.svelte';
  import { WBT } from './words-bots';
  import { WB13 } from './words-r13';
  import { WB24 } from './words-r24-botset';
  import { effortsOf, modelLabel } from '../agents-a';
  import Pick from '../ui/Pick.svelte';

  let { bot }: { bot: Bot } = $props();
  const app = useApp();
  const b = bots(app);
  const wk = work(app);
  const touch = $derived(app.layout !== 'computer');
  // svelte-ignore state_referenced_locally
  const start = bot;
  let name = $state(start.name);
  let color = $state(start.face.color);
  let blot = $state<string | undefined>(start.face.blot);
  let letters = $state(start.face.initials);
  let picture = $state<string | undefined>(start.face.picture);
  let agentId = $state(start.agentId);
  let model = $state(start.model ?? '');
  let effort = $state(start.effort ?? '');
  let brief = $state(start.brief);
  let access = $state<Access>(start.access);
  let hour = $state(start.caps.hour);
  let day = $state(start.caps.day);
  let watch = $state<BotWatch>(structuredClone($state.snapshot(start.watch)));
  let limitOn = $state(start.watch.limitPct !== undefined);
  let limitPct = $state(start.watch.limitPct ?? 80);
  let talk = $state<Talk>({ ...BOT_TALK, ...start.talk });
  let asking = $state(false);
  let editing = $state(false);
  const agent = $derived(app.agent(agentId));
  const shownLetters = $derived(letters.trim() || initials(name || '?'));
  const face = $derived({ color, ...(blot ? {blot} : {}), initials: shownLetters.slice(0, 2).toUpperCase(), ...(picture ? { picture } : {}) });
  const badCaps = $derived(!(hour >= 1 && hour <= 120 && day >= 1 && day <= 1000 && hour <= day));
  const taken = $derived(b.list.some((x) => x.id !== bot.id && x.name.trim().toLowerCase() === name.trim().toLowerCase()));
  const badPct = $derived(limitOn && !(limitPct >= 1 && limitPct <= 100));
  const badStuck = $derived(!(talk.stuckAfter >= 1 && talk.stuckAfter <= 60));
  const valid = $derived(!!name.trim() && !taken && !badCaps && !badPct && !!agentId && !badStuck);
  const threads = $derived([...app.shells.values()].sort((a, c) => c.updatedAt - a.updatedAt).slice(0, 30));
  const SCOPES: WatchScope[] = ['none', 'all', 'projects', 'threads'];
  const hasDaybreak = $derived(programs(agent).length > 0);
  const activeProgram = $derived(hasDaybreak ? program(model) : undefined);
  const availableModels = $derived(choices(agent, activeProgram));
  function pickModel(id: string) {
    model = id;
    if (effort && !effortsOf(agent, model).includes(effort)) effort = '';
  }
  const efforts = $derived(agent ? effortsOf(agent, model) : []);
  const cap = (s: string) => s[0].toUpperCase() + s.slice(1);

  // Full access is held: 700 ms of a press, or of Enter or Space held down.
  let holding = $state(false);
  let holdT: ReturnType<typeof setTimeout> | undefined;
  function holdStart() {
    if (holding || access === 'fullAccess') return;
    holding = true;
    holdT = setTimeout(() => {
      holding = false;
      access = 'fullAccess';
    }, 700);
  }
  function holdEnd() {
    holding = false;
    clearTimeout(holdT);
  }

  function toggle(list: 'projectIds' | 'threadIds', id: string) {
    const have = watch[list] ?? [];
    watch[list] = have.includes(id) ? have.filter((x) => x !== id) : [...have, id];
  }
  let picIn: HTMLInputElement | undefined = $state();
  const picKey = $derived('botface:' + bot.id);
  const picDraft = $derived(wk.drafts.get(picKey)?.at(-1));
  $effect(() => {
    if (picDraft?.attachment) picture = picDraft.attachment.id;
  });
  function pickPicture(list: FileList | null | undefined) {
    const f = list?.[0];
    if (f && f.type.startsWith('image/')) attach(app, picKey, [f]);
  }

  // Save as you go: what the fields say now, as the engine takes it.
  const draft = $derived.by((): BotPut => {
    const w: BotWatch = { ...$state.snapshot(watch) };
    if (limitOn) w.limitPct = Math.max(1, Math.min(100, Math.round(limitPct)));
    else delete w.limitPct;
    return { name: name.trim(), face, agentId, model, effort, brief: brief.trim(), access, caps: { hour, day }, watch: w, talk: { ...$state.snapshot(talk), stuckAfter: Math.round(talk.stuckAfter) } };
  });
  let sent = '';
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending: string | null = null;
  async function send(j: string) {
    timer = undefined;
    pending = null;
    if (j === sent) return;
    sent = j;
    saveState.saving = true;
    const done = await b.put({ id: bot.id, ...(JSON.parse(j) as BotPut) });
    saveState.saving = false;
    if (!done) saveState.bad = true;
  }
  $effect(() => {
    const j = JSON.stringify(draft);
    if (!sent) {
      sent = j;
      return;
    }
    clearTimeout(timer);
    saveState.bad = !valid;
    if (!valid || j === sent) return;
    pending = j;
    timer = setTimeout(() => void send(j), 500);
  });
  onMount(() => {
    saveState.bad = false;
    if (b.focus) {
      document.getElementById('bsec-' + b.focus)?.scrollIntoView({ block: 'start' });
      b.focus = null;
    }
  });
  onDestroy(() => {
    clearTimeout(holdT);
    clearTimeout(timer);
    // Leaving with a change on its way: it is saved now, not lost.
    if (pending) void send(pending);
    saveState.bad = false;
  });
  // On or off is its own put at once (the head's More menu sends the same).
  const on = $derived(bot.on);
  const setOn = () => void b.put({ id: bot.id, on: !bot.on });
  const guardPct = (used: number, cap: number) => Math.min(100, (used / Math.max(1, cap)) * 100);
  // The strip's line, from the bot's real state: on or off, what it watches (as saved), the agent it runs on.
  const status = $derived(
    WB24.status({
      on,
      paused: b.paused,
      scope: bot.watch.scope,
      n: bot.watch.scope === 'projects' ? (bot.watch.projectIds?.length ?? 0) : (bot.watch.threadIds?.length ?? 0),
      agent: app.agentName(bot.agentId),
    }),
  );
  const TELLS = [
    ['needs', WB13.needs],
    ['fails', WB13.fails],
    ['finishes', WB13.finishes],
  ] as const;
  const TALK_ROWS: ['quick' | 'pickModel' | 'sayWorking', string, string][] = [
    ['quick', WB24.quick, WB24.quickNote],
    ['pickModel', WB24.pickModel, WB24.pickModelNote],
    ['sayWorking', WB24.sayWorking, WB24.sayWorkingNote],
  ];
  const guardRows = $derived<['hour' | 'day', string, number][]>([
    ['hour', WB24.perHour, bot.runsHour],
    ['day', WB24.perDay, bot.runsDay],
  ]);
</script>

{#snippet gh(title: string, glyph: string, note?: string)}
  <h3 class="b24gh"><span><Icon name={glyph} size={16}/>{title}</span>{#if note}<small>{note}</small>{/if}</h3>
{/snippet}

{#snippet sw(isOn: boolean, label: string, onclick: () => void)}
  <button class="k sw bsw" role="switch" aria-checked={isOn} aria-label={label} {onclick}><span class="bx" class:on={isOn}></span></button>
{/snippet}

<div class="db botset sett b24" class:touch aria-label={WB13.sections}>
  {#if touch}<p class="snote bsvd" class:bad={saveState.bad} role="status">{#if saveState.bad}<Icon name="circle-alert" size={14} />{WB13.notSaved}{:else}<Icon name="check" size={14} />{saveState.saving ? WB13.saving : WB13.savesAsMade}{/if}</p>{/if}

  <!-- The identity strip: face, name and colours, what it does now, Picture and the on switch. -->
  <section class="bid" id="bsec-on" aria-label={WB24.nameField}>
    <span class="bidface" id="bsec-look"><BotFace bot={{ id: bot.id, face }} size="big" px={touch ? 48 : 56} /></span>
    <span class="bidname">
      <!-- As wide as its words (a name is at most 40 letters), so the colours sit just after it. -->
      <input class="bnamei" size="1" maxlength="40" aria-label={WB24.nameField} placeholder={WBT.newName} bind:value={name} autocomplete="off" spellcheck="false" style:width="calc({Math.max(4, [...(name || WBT.newName)].length) + 1}ch + 14px)" />
    </span>
    <span class="b24dots" role="radiogroup" aria-label={WB24.colours}>
      {#each FACE_COLOURS as c (c)}
        <button class="b24dot k" role="radio" aria-checked={tint(color) === c && !picture} aria-label={WBT.colour} onclick={() => ((color = c), (picture = undefined))}><span class="dotc" style:background={c}></span></button>
      {/each}
    </span>
    <p class="bidst">{status}</p>
    <span class="bidpic">
      {#if picture}<button class="lk k" onclick={() => (picture = undefined)}>{WBT.noPicture}</button>{/if}
      <button class="btn out sm k" onclick={() => picIn?.click()}>{WB13.picture}</button>
      <input bind:this={picIn} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={() => pickPicture(picIn?.files)} />
    </span>
    <span class="bidon">{@render sw(on, WB24.onSwitch(bot.name), setOn)}</span>
  </section>
  <ExpressionPicker {face} choose={key => { blot=key; picture=undefined; }} />
  {#if taken}<p class="snote out bad bnote">{WBT.nameTaken}</p>{/if}

  <section class="bsg" id="bsec-runs">
    {@render gh(WB24.runsOn, 'bot')}
    <div class="card bbox">
      <div class="b24row b24run">
        <span class="b24l b24lw">{WB24.agent}</span>
        <span class="b24pk">
          <label class="b24pl" for="bot-agent">{WB24.agent}</label>
          <Pick id="bot-agent" label={WB24.agent} pick="bot-agent" value={agentId} options={app.agents.filter((a) => a.installed).map((a) => ({ value: a.id, label: a.name, disabled: !!a.problem }))} onpick={(v) => ((agentId = v), (model = ''), (effort = ''))} />
        </span>
        {#if agent?.models.length}
          <span class="b24pk">
            <label class="b24pl" for="bot-model">{WB24.model}</label>
            <Pick id="bot-model" label={WB24.model} pick="bot-model" value={model} options={[...(activeProgram ? [] : [{ value: '', label: WB24.agentsModel }]), ...availableModels.map((m) => ({ value: m.id, label: plainName(modelLabel(m, agent.models)) }))]} onpick={pickModel} />
          </span>
        {/if}
        {#if efforts.length}
          <span class="b24pk">
            <label class="b24pl" for="bot-effort">{WB24.effort}</label>
            <Pick id="bot-effort" label={WB24.effort} pick="bot-effort" value={effort} options={[{ value: '', label: WB24.ownEffort }, ...efforts.map((ef) => ({ value: ef, label: cap(ef) }))]} onpick={(v) => (effort = v)} />
          </span>
        {/if}
      </div>
      {#if agent && hasDaybreak}
        <div class="b24row"><span class="b24l">Model program</span><DaybreakSwitch {agent} {model} pick={pickModel} /></div>
      {/if}
    </div>
    {#if agent && !agent.can?.includes('tools')}<p class="snote out bnote" data-no-tools>{WBT.noTools(agent.name, agent.id.startsWith('acp:'))}</p>{/if}
  </section>

  <section class="bsg" id="bsec-watch">
    {@render gh(WB24.watching, 'eye', WB24.watchingNote)}
    <div class="card bbox">
      <div class="b24row bwrap">
        <span class="b24l">{WB24.watches}</span>
        <div class="seg3 botsc" role="radiogroup" aria-label={WBT.watch}>
          {#each SCOPES as s (s)}
            <button class="k" class:on={watch.scope === s} role="radio" aria-checked={watch.scope === s} onclick={() => (watch.scope = s)}>{WB24.scope[s]}</button>
          {/each}
        </div>
      </div>
      {#if watch.scope === 'projects'}
        <div class="b24row b24chips" role="group" aria-label={WB24.pickProjects}>
          {#each app.projects as p (p.id)}
            {@const ticked = !!watch.projectIds?.includes(p.id)}
            <button class="b24chip k" class:on={ticked} role="checkbox" aria-checked={ticked} onclick={() => toggle('projectIds', p.id)}><ProjectIcon project={p} size={14} /><span class="ell bidi">{p.name}</span>{#if ticked}<Icon name="check" size={12} />{/if}</button>
          {:else}<span class="bsub">{WBT.noProjects}</span>{/each}
        </div>
      {:else if watch.scope === 'threads'}
        <div class="b24row b24chips bsthreads" role="group" aria-label={WB24.pickThreads}>
          {#each threads as t (t.id)}
            {@const ticked = !!watch.threadIds?.includes(t.id)}
            <button class="b24chip k" class:on={ticked} role="checkbox" aria-checked={ticked} onclick={() => toggle('threadIds', t.id)}><span class="ell bidi">{t.title || WBT.untitled}</span>{#if ticked}<Icon name="check" size={12} />{/if}</button>
          {:else}<span class="bsub">{WBT.noThreads}</span>{/each}
        </div>
      {/if}
      {#if watch.scope !== 'none'}
        <div class="b24row bwrap btells" role="group" aria-label={WB24.tellWhen}>
          <span class="b24l">{WB24.tellWhen}</span>
          <span class="b24tchips">
            {#each TELLS as [key, label] (key)}
              <button class="b24chip k" class:on={watch[key]} role="checkbox" aria-checked={watch[key]} onclick={() => (watch[key] = !watch[key])}>{#if watch[key]}<Icon name="check" size={12} />{/if}{label}</button>
            {/each}
          </span>
        </div>
      {/if}
      <div class="b24row blim">
        <span class="b24l">{WB24.nearLimit}</span>
        <label class="bpct"><input class="field num" type="number" min="1" max="100" aria-label={WB13.limitPct} bind:value={limitPct} disabled={!limitOn} /><span>{WB24.pctUsed}</span></label>
        {@render sw(limitOn, WB24.nearLimit, () => (limitOn = !limitOn))}
      </div>
    </div>
    {#if badPct}<p class="snote out bad bnote">{WBT.limitAt(limitPct)}</p>{/if}
  </section>

  <section class="bsg" id="bsec-level">
    {@render gh(WB24.level, 'shield')}
    <div class="card bbox">
      <div class="b24row blevel">
        <div class="blad botlv" role="radiogroup" aria-label={WBT.level}>
          {#each ACCESS_LEVELS as a (a)}
            {#if a === 'fullAccess'}
              <button
                class="bstep k bhold"
                class:on={access === a}
                class:holding
                role="radio"
                aria-checked={access === a}
                aria-label={access === a ? WB24.levelName(a) : WB24.holdTip}
                title={access === a ? undefined : WB24.holdTip}
                onpointerdown={holdStart}
                onpointerup={holdEnd}
                onpointerleave={holdEnd}
                onpointercancel={holdEnd}
                onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && !e.repeat && (e.preventDefault(), holdStart())}
                onkeyup={holdEnd}><span class="hbar" aria-hidden="true"></span><AccessChip access={a} plain /></button>
            {:else}
              <button class="bstep k" class:on={access === a} role="radio" aria-checked={access === a} onclick={() => (access = a)}><AccessChip access={a} plain /></button>
            {/if}
          {/each}
        </div>
        {#if access === 'fullAccess'}
          <p class="blvnote bad" role="status"><Icon name="shield-alert" size={14} />{WB24.fullWarn}</p>
        {:else}
          <p class="blvnote">{WB24.levelNote(access)} {WB24.holdHint}</p>
        {/if}
      </div>
      {#if app.has('thread-tools')}<BotLumen bind:talk {name} {access} />{/if}
    </div>
  </section>

  <section class="bsg" id="bsec-guard">
    {@render gh(WB24.guard, 'clock', WB24.guardNote)}
    <div class="card bbox b24guard">
      {#each guardRows as [k, label, used] (k)}
        <div class="b24row bgcell">
          <label class="b24l" for="bot-{k}">{label}</label>
          {#if k === 'hour'}
            <input id="bot-hour" class="field bsnum num" type="number" min="1" max="120" bind:value={hour} />
          {:else}
            <input id="bot-day" class="field bsnum num" type="number" min="1" max="1000" bind:value={day} />
          {/if}
          <i class="bmeter" aria-hidden="true"><b style:transform="scaleX({guardPct(used, k === 'hour' ? hour : day) / 100})"></b></i>
          <span class="bused num">{WB24.used(used)}</span>
        </div>
      {/each}
    </div>
    {#if badCaps}<p class="snote out bad bnote">{WB13.guardBad}</p>{/if}
  </section>

  <section class="bsg" id="bsec-talk">
    {@render gh(WB24.talk, 'message-square')}
    <div class="card bbox btalk">
      <div class="b24row bbrief" id="bsec-brief">
        <span class="b24l2">
          <b>{WB24.whoItIs}</b>
          {#if !editing}<span class="bclamp">{brief.trim() || WB24.briefEmpty}</span>{/if}
        </span>
        <button class="btn out sm k b24edit" aria-expanded={editing} onclick={() => (editing = !editing)}>{editing ? WB24.done : WB24.edit}</button>
      </div>
      {#if editing}
        <div class="b24row bbriefed">
          <!-- svelte-ignore a11y_autofocus -->
          <textarea class="field area bsbrief" rows="5" maxlength="8000" aria-label={WBT.brief} bind:value={brief} autofocus></textarea>
          <span class="bsub">{WBT.briefHint}</span>
        </div>
      {/if}
      <VoiceSlot part="botvoice" {bot} row />
      {#each TALK_ROWS as [k, label, note] (k)}
        <button class="fl sw k b24row bswr" role="switch" aria-checked={talk[k]} onclick={() => (talk[k] = !talk[k])}>
          <span class="swt"><b>{label}</b><span>{note}</span></span>
          <span class="bx" class:on={talk[k]}></span>
        </button>
      {/each}
      <div class="b24row bstuck">
        <label class="b24l2" for="bot-stuck"><b>{WB24.stuckAfter}</b><span>{WB24.stuckNote(talk.stuckAfter)}</span></label>
        <input id="bot-stuck" class="field bsnum num" type="number" min="1" max="60" bind:value={talk.stuckAfter} />
        <span class="bunit">{WB24.min}</span>
      </div>
    </div>
    {#if badStuck}<p class="snote out bad bnote">{WB24.stuckBad}</p>{/if}
  </section>

  {#if app.has('bot-channels')}
    {#await import('./channels/ChannelsPart.svelte') then P}<P.default {bot} />{/await}
  {/if}

  <section class="bsg brmg" id="bsec-remove">
    {#if asking}
      <div class="card t-red bsask" role="alertdialog" aria-label={WBT.remove}>
        <p>{WBT.removeAsk(bot.name)}</p>
        <div class="keys"><button class="btn out sm k" onclick={() => (asking = false)}>{WBT.cancel}</button><button class="btn pri sm k bsrm" onclick={() => b.remove(bot.id)}>{WBT.removeKey}</button></div>
      </div>
    {:else}
      <div class="brmrow"><button class="lk red k brm" onclick={() => (asking = true)}>{WB24.remove(bot.name)}</button></div>
    {/if}
  </section>
</div>
