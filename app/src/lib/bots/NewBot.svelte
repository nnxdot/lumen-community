<script lang="ts">
  import DaybreakSwitch from '../ui/DaybreakSwitch.svelte';
  import { choices, plainName, program, programs } from '../daybreak';
  // New bot (round 13, computer-new-bot.png and phone-new-bot-light.png): three things make a bot, its name and face,
  // the agent it runs on, and its voice; the rest is in its Settings once it is made. On a computer one page in three
  // numbered parts with a live preview beside them and Make pinned to the foot; on a phone and the Fold three short
  // steps with the one key at the bottom, where the thumb is. The original blank flow starts on. Templates start off until reviewed.
  import { onMount } from 'svelte';
  import { BOT_TALK, type BotPut } from '../protocol/types';
  import { useApp } from '../state/context';
  import { dragRegion } from '../shell/window.svelte';
  import Icon from '../ui/Icon.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import ListKey from '../screens/ListKey.svelte';
  import { initials } from '../faces';
  import { attach, work } from '../state/work.svelte';
  import { leftOf } from '../usage';
  import { effortsOf, modelLabel } from '../agents-a';
  import { voice } from '../voice/voice.svelte';
  import VIcon from '../voice/VIcon.svelte';
  import { WV } from '../voice/words-voice';
  import BotFace from './BotFace.svelte';
  import { bots } from './bots.svelte';
  import { templates, uniqueBotName } from './overview';
  import ExpressionPicker from './ExpressionPicker.svelte';
  import { FACE_COLOURS, tint } from './palette';
  import { WBT } from './words-bots';
  import { WB13 } from './words-r13';
  import Pick from '../ui/Pick.svelte';

  const app = useApp();
  const b = bots(app);
  const wk = work(app);
  const touch = $derived(app.layout !== 'computer');
  const usable = $derived(app.agents.filter((a) => a.installed));
  let name = $state('');
  let color = $state<string>(FACE_COLOURS[4] ?? FACE_COLOURS[0]);
  let blot = $state<string | undefined>(undefined);
  let letters = $state('');
  let brief = $state('');
  let hour = $state(10);
  let project = $state('');
  let offered = '';
  const validHour = $derived(Number.isInteger(hour) && hour >= 1 && hour <= 60);
  let role = $state(-1);
  function applyRole(i: number) {
    const [suggestion, , description, tint] = templates[i];
    if (!name || name === offered) name = offered = uniqueBotName(suggestion,b.list);
    color = FACE_COLOURS[tint];
    blot = ['wink','mlem','sly','hehe'][i];
    brief = description;
    role = i;
  }
  let picture = $state<string | undefined>();
  let agentId = $state(app.agents.find((a) => a.installed && !a.problem)?.id ?? '');
  let model = $state('');
  let effort = $state('');
  let voiceId = $state('');
  let step = $state(1);
  let making = $state(false);
  const agent = $derived(app.agent(agentId));
  const shownName = $derived(name.trim() || WBT.newName);
  const shownLetters = $derived(letters.trim() || initials(shownName));
  const face = $derived({ color, ...(blot ? {blot} : {}), initials: shownLetters.slice(0, 2).toUpperCase(), ...(picture ? { picture } : {}) });
  const taken = $derived(b.list.some((x) => x.name.trim().toLowerCase() === name.trim().toLowerCase()));
  const can = $derived(!!name.trim() && !taken && validHour && !!agentId && !agent?.problem && !making);
  const hasDaybreak = $derived(programs(agent).length > 0);
  const activeProgram = $derived(hasDaybreak ? program(model) : undefined);
  const availableModels = $derived(choices(agent, activeProgram));
  function pickModel(id: string) {
    model = id;
    if (effort && !effortsOf(agent, model).includes(effort)) effort = '';
  }
  const efforts = $derived(agent ? effortsOf(agent, model) : []);
  const voices = $derived(voice.caps?.speak.ok ? voice.caps.speak.voices : []);
  onMount(() => void voice.load());

  /** What each agent's row says beside its name: ready, with its week's share left where read; or why it can't. */
  function status(id: string): string {
    const a = app.agent(id);
    if (!a) return '';
    if (a.problem) return a.problem === 'not-signed-in' ? WB13.signIn : WB13.cannot;
    if (!a.can?.includes('tools')) return WB13.readyNoTools;
    const w = app.usage.find((u) => u.agentId === id && u.readable)?.windows.find((x) => x.name === 'week' && !x.model);
    return w ? WB13.readyWeek(leftOf(w)) : WB13.ready;
  }
  let picIn: HTMLInputElement | undefined = $state();
  const picDraft = $derived(wk.drafts.get('botface:new')?.at(-1));
  $effect(() => {
    if (picDraft?.attachment) picture = picDraft.attachment.id;
  });
  function pickPicture(list: FileList | null | undefined) {
    const f = list?.[0];
    if (f && f.type.startsWith('image/')) attach(app, 'botface:new', [f]);
  }
  async function make() {
    if (!can) return;
    making = true;
    const p: BotPut = { name: name.trim(), face, agentId, model, effort, brief: brief.trim(), access: 'plan', caps: { hour, day: 60 }, on: role < 0, watch: { ...(project ? { scope: 'projects' as const, projectIds: [project] } : {scope: 'none' as const}), needs: true, fails: true, finishes: false }, talk: { ...BOT_TALK } };
    const done = await b.put(p);
    making = false;
    if (!done) return;
    if (voiceId) voice.setBotVoice(done.id, voiceId);
    b.open(done.id, 'chat');
  }
  const cancel = () => (b.making = false);
  const hear = () => void voice.say(WV.sample(shownName), { voice: voiceId || undefined });
  function next() {
    if (step === 1 && (!name.trim() || taken || !validHour)) return;
    if (step < 3) step++;
    else void make();
  }
</script>

{#snippet faceStep(big: number)}
  <div class="btemplates">
    <Pick label="Start from a template" pick="bot-template" value={String(role)} options={[{ value: '-1', label: 'Choose a template', disabled: true }, ...templates.map(([n,r],i) => ({ value: String(i), label: n ? n + ' · ' + r : r }))]} onpick={v => applyRole(Number(v))} />
    {#if role >= 0}
      <label>Standing instructions<textarea class="field area" rows="3" maxlength="8000" bind:value={brief}></textarea></label>
      <Pick label="Watch project" pick="bot-project" value={project} options={[{value:'',label:'No project watch'}, ...app.projects.map(p => ({value:p.id,label:p.name}))]} onpick={v => project = v}/>
      <label>Runs per hour<input class="field" type="number" min="1" max="60" step="1" bind:value={hour}/></label>
      <small>Starts off in Plan on {app.machines.find(m => m.self)?.name || 'this computer'}. Up to 60 runs a day. Watches report questions and failures.</small>
      {#if !validHour}<small role="alert">Choose a whole number from 1 to 60.</small>{/if}
    {/if}
  </div>
  <div class="nbface">
    <BotFace bot={{ id: 'new', face }} size="big" px={big} />
    <div class="nbf">
      <div class="nbnm">
        <label class="nbl"><span class="note">{WBT.name}</span><input class="field" maxlength="40" aria-label={WBT.name} placeholder={WBT.newName} bind:value={name} autocomplete="off" /></label>
      </div>
      {#if taken}<p class="snote out bad">{WBT.nameTaken}</p>{/if}
      <div class="nbcol">
        {#if touch}<span class="note">{WBT.colour}</span>{/if}
        <span class="swatches" role="radiogroup" aria-label={WBT.colour}>
          {#each FACE_COLOURS as c (c)}
            <button class="ib k sw1" role="radio" aria-checked={tint(color) === c && !picture} aria-label={WBT.colour} onclick={() => ((color = c), (picture = undefined))}><span class="dotc" style:background={c}>{#if tint(color) === c && !picture}<Icon name="check" size={touch ? 14 : 11} />{/if}</span></button>
          {/each}
          {#if !touch}<button class="lk k" onclick={() => picIn?.click()}><Icon name="paperclip" size={14} />{WB13.picture}</button>{/if}
        </span>
      </div>
      {#if touch}<button class="btn out k nbpic" onclick={() => picIn?.click()}><Icon name="paperclip" size={17} />{WB13.usePicture}</button>{/if}
      <input bind:this={picIn} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={() => pickPicture(picIn?.files)} />
    </div>
  </div>
  <ExpressionPicker {face} choose={key => { blot=key; picture=undefined; }} />
{/snippet}

{#snippet agentStep()}
  <div class="card nbags" role="radiogroup" aria-label={WBT.agent}>
    {#each usable as a (a.id)}
      <button class="k nbag" class:on={agentId === a.id} role="radio" aria-checked={agentId === a.id} aria-disabled={!!a.problem} onclick={() => !a.problem && ((agentId = a.id), (model = ''), (effort = ''))}>
        <span class="r" aria-hidden="true"></span><AgentIcon agentId={a.id} size={16} /><b class="ell">{a.name}</b><span class="s ell">{status(a.id)}</span>
      </button>
    {/each}
  </div>
  {#if agent && (agent.models.length || efforts.length)}
    {#if agent && hasDaybreak}
      <div class="b24row"><DaybreakSwitch {agent} {model} pick={pickModel} /></div>
    {/if}
    <div class="nbsel">
      {#if agent.models.length}
        <label class="selw"><span class="sr">{WBT.model}</span>
          <Pick label={WBT.model} pick="nb-model" value={model} options={[...(activeProgram ? [] : [{ value: '', label: WB13.modelOf(WBT.agentsOwn) }]), ...availableModels.map((m) => ({ value: m.id, label: WB13.modelOf(plainName(modelLabel(m, agent.models))) }))]} onpick={pickModel} />
        </label>
      {/if}
      {#if efforts.length}
        <label class="selw"><span class="sr">{WBT.effort}</span>
          <Pick label={WBT.effort} pick="nb-effort" value={effort} options={[{ value: '', label: WB13.effortOf(WB13.itsOwn) }, ...efforts.map((ef) => ({ value: ef, label: WB13.effortOf(ef[0].toUpperCase() + ef.slice(1)) }))]} onpick={(v) => (effort = v)} />
        </label>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet voiceStep()}
  {#if voices.length}
    <div class="nbsel">
      <label class="selw grow"><span class="sr">{WV.botVoice}</span>
        <Pick id="nb-voice" label={WV.botVoice} pick="nb-voice" value={voiceId} options={[{ value: '', label: WV.systemVoice }, ...voices.map((v) => ({ value: v.id, label: `${v.name} · ${v.lang}` }))]} onpick={(v) => (voiceId = v)} />
      </label>
      <button class="btn out k nbhear" onclick={hear}><VIcon name="volume-2" size={15} />{WV.hear}</button>
    </div>
  {:else}
    <p class="snote">{WB13.noVoice}</p>
  {/if}
{/snippet}

{#if touch}
  <div class="nbp" data-step={step}>
    <div class="pnav nbpnav">
      <div class="rowx">
        <button class="rb k" aria-label={step > 1 ? WB13.back : WBT.cancel} onclick={() => (step > 1 ? step-- : cancel())}><Icon name={step > 1 ? 'chevron-left' : 'x'} size={19} /></button>
        <span class="mid"><b>{WB13.newBot}</b><span>{WB13.stepOf(step)}</span></span>
        <span class="rbs"></span>
      </div>
      <div class="nbprog" aria-hidden="true">{#each [1, 2, 3] as i (i)}<i class:on={i <= step}></i>{/each}</div>
    </div>
    <div class="nbpbody">
      {#if step === 1}{@render faceStep(88)}{:else if step === 2}<h3 class="nbh">{WB13.step2}</h3>{@render agentStep()}{:else}<h3 class="nbh">{WB13.step3}</h3>{@render voiceStep()}{/if}
    </div>
    <div class="nbpfoot">
      <p class="note">{WB13.nextHint(step)}</p>
      <button class="btn pri k nbnext" aria-disabled={step === 1 ? !name.trim() || taken || !validHour : step === 3 ? !can : !agentId} onclick={next}>
        {#if step < 3}{WB13.next}<Icon name="arrow-right" size={18} />{:else}<Icon name="bot" size={17} />{WB13.make(name)}{/if}
      </button>
    </div>
  </div>
{:else}
  <div class="nbc">
    <div class="dh bth lsk" data-tauri-drag-region={dragRegion}>
      <ListKey />
      <div class="crumb"><button class="lk k nbcr" onclick={cancel}>{WBT.bots}</button><Icon name="chevron-right" size={13} /><b>{WB13.newBot}</b></div>
    </div>
    <div class="db nbbody">
      <div class="nbgrid">
        <div class="nbsteps">
          <section class="nbstep"><span class="stn" aria-hidden="true">1</span><div><h3>{WB13.step1}</h3>{@render faceStep(52)}</div></section>
          <section class="nbstep"><span class="stn" aria-hidden="true">2</span><div><h3>{WB13.step2}</h3>{@render agentStep()}</div></section>
          <section class="nbstep"><span class="stn" aria-hidden="true">3</span><div><h3>{WB13.step3}</h3>{@render voiceStep()}</div></section>
        </div>
        <aside class="nbprev" aria-label={WB13.howShows(shownName)}>
          <h4>{WB13.howShows(shownName)}</h4>
          <div class="nbrow">
            <span class="nbav"><BotFace bot={{ id: 'new', face }} size="big" px={26} /><span class="bdot" aria-hidden="true"></span></span>
            <span class="nbt1"><b class="ell bidi">{shownName}</b><BotLabel /></span><span class="nbtm">{WB13.now}</span>
            <span class="nbt2"><b>{WB13.new}</b><span class="ell">{WB13.runsOnAgent(agent?.name ?? '')}</span></span>
          </div>
          <div class="nbsay"><BotFace bot={{ id: 'new', face }} size="big" px={22} /><p class="bub bb">{WB13.hello(shownName, agent?.name ?? '')}</p></div>
          <p class="note">{WB13.helloNote}</p>
        </aside>
      </div>
    </div>
    <div class="nbfoot">
      <span class="note">{WB13.threeThings}</span>
      <span class="sp"></span>
      <button class="btn out k" onclick={cancel}>{WBT.cancel}</button>
      <button class="btn pri k nbmake" aria-disabled={!can} onclick={make}><Icon name="bot" size={15} />{WB13.make(name)}</button>
    </div>
  </div>
{/if}
