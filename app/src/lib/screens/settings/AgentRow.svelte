<script lang="ts">
  import { inUsage } from "../../usage";
  // One agent in Settings → Agents (polish10-computer p10, polish10-phone p7). On a computer one row: its mark, its
  // name in its colour, its state, its version, and what is left of its limit at the right; under it its models as
  // words and what a new thread with it starts on (two menu keys); then what it cannot do through Lumen, said as what
  // it means, and an agent to sign in shows its command in a row of its own. On a phone a card of the same head, the
  // models as one line of names, then Model and Effort as plain rows that open a sheet. Nothing is cut that matters:
  // a long list of models ends in "+N more", all of them in its tooltip.
  import type { Snippet } from 'svelte';
  import { useApp } from '../../state/context';
  import AgentPic from '../../ui/AgentPic.svelte';
  import BotLabel from '../../ui/BotLabel.svelte';
  import Icon from '../../ui/Icon.svelte';
  import AccessNote from '../../ui/AccessNote.svelte';
  import type { Agent } from '../../protocol/types';
  import { W } from '../../words';
  import { WS } from '../../words-settings';
  import { WR } from '../../words-settings-r5';
  import { W9 } from './words-r9';
  import { setSettings } from '../../state/settings';
  import { W14S } from './words-r14-set';
  import { effortsOf, modelLabel } from '../../agents-a';
  import { leftOf } from './left';
  import AgentState from './AgentState.svelte';
  import AgentLeft from './AgentLeft.svelte';
  import PickRow from './PickRow.svelte';
  import AgentFix from './AgentFix.svelte';
  import { WR12A } from './words-r12-set';
  import { modelName as nameOf } from '../../models-r12';
  import './agents-r12.css';
  import './r18-polish.css';
  import AgentKeyLine from './AgentKeyLine.svelte';
  import AgentMissing from './AgentMissing.svelte';
  import { agentJobs } from '../../state/agent-jobs.svelte';
  import { WM } from './words-missing';

  let { agent: a, checking = false, again, extra }: { agent: Agent; checking?: boolean; again: () => void; extra?: Snippet } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const s = $derived(app.settings);
  const model = $derived(s?.defaultModels[a.id]);
  const effort = $derived(s?.defaultEfforts[a.id]);
  const modelName = (id?: string) => {
    const m = id ? a.models.find((x) => x.id === id) : undefined;
    return m ? nameOf(m) : id;
  };
  const own = $derived(a.defaultModel ? modelName(a.defaultModel) : undefined);
  const ready = $derived(a.installed && !a.problem && !a.checking);
  // r12-settings: the plan its account is on, as its own program says it; nothing where it says none.
  const plan = $derived(a.installed && !a.checking && a.problem !== 'not-signed-in' ? a.plan : undefined);
  const left = $derived(leftOf(app.usage, a.id));
  const usage = $derived(app.usage.find((u) => u.agentId === a.id));
  // Round 18 (a tester's note: "after its first run, I have no clue what this means"): it says what shows then, and a
  // bot's row has none (a bot's limits are its agent's, shown on that agent's row).
  const firstRun = $derived(ready && left === null && !!usage && inUsage(usage, a) && a.id !== 'fake');
  const MAX = 3;
  const names = $derived(a.models.map(nameOf));
  const modelsLine = $derived(names.length > MAX ? `${names.slice(0, MAX).join(' · ')} · ${WR.moreModels(names.length - MAX)}` : names.join(' · '));
  const lacks = $derived(app.has('access-notes') && a.can && a.installed && a.id !== 'fake' ? W9.cant(a.can) : '');
  const told = $derived(app.has('access-notes') && a.installed ? (['plan', 'acceptEdits', 'auto', 'fullAccess'] as const).filter((l) => a.accessNotes?.[l]) : []);
  const efforts = $derived(effortsOf(a, model));
  const showStarts = $derived(!!s && a.installed && (a.models.length > 0 || efforts.length > 0));
  // Round 14 (Sam's 7): nothing chosen reads as the model it starts on, or "Default model"; "Default effort".
  const modelOpts = $derived([{ id: '', label: W14S.byDefault, ...(own ? { sub: own } : {}) }, ...a.models.map((m) => ({ id: m.id, label: modelLabel(m, a.models) }))]);
  // Round 18 (a tester's note): on a phone the row already says Effort, so its value is "Default" or "High", not
  // "Default effort". Lane polish (Sam's item 13): the computer says the same, its inline keys now with their label
  // beside them ("Model", "Effort"; r18-polish.css), so the short words read right there too.
  const effortWord = (x: string) => x[0].toUpperCase() + x.slice(1);
  const effortOpts = $derived([{ id: '', label: W14S.defaultShort }, ...efforts.map((x) => ({ id: x, label: effortWord(x) }))]);
  const modelValue = $derived(modelName(model) ?? own ?? W14S.defaultModel);
  const effortValue = $derived(effort ? effortWord(effort) : W14S.defaultShort);
  const computer = $derived(app.machines.find((m) => m.self)?.name ?? app.machineName);
  // AGENTSETUP.md: Install, Sign in and Update from here (AgentFix); the command row stays for the agents Lumen
  // can't sign in itself, and for an engine before it.
  const setup = $derived(app.has('agent-setup'));
  const ownSignIn = $derived(setup && ['claude', 'codex', 'cursor', 'muse', 'devin'].includes(a.base ?? a.id));
  // r16-devin: one that isn't installed says what it is and how to get it, unless its install is running (AgentFix).
  const missing = $derived(!a.installed && a.problem !== 'not-here' && agentJobs.get(a.id)?.state !== 'working');
  // Sam: "Devin has an ACP and i told you to support it": it says it runs through ACP, as an ACP agent does.
  const acp = $derived(!a.bot && ((a.base ?? a.id) === 'devin' || a.id.startsWith('acp:')));
</script>

<div class="card agent arow" class:off={!a.installed} class:phone={touch} data-agent={a.id}>
  <div class="fl ah">
    <span class="amk" aria-hidden="true"><AgentPic agentId={a.id} size={touch ? 22 : 18} face="conv" /></span>
    {#if touch}
      <span class="anm">
        <span class="anl"><b class="ell bidi">{a.name}</b>{#if a.bot}<BotLabel />{/if}<AgentState agent={a} /></span>
        <!-- r17-agents: Through ACP is never cut (it read "version 3000.15.14 · …" at 360): beside it the number alone,
             which gives way first. -->
        <span class="vs num avl"><span class="ell">{a.installed ? (a.version ? (acp ? a.version : WR.version(a.version)) : '') : missing ? '' : setup && app.client && computer ? `Not on ${computer}` : WR.notOnThis}</span>{#if acp}<span class="athru">{a.installed && a.version ? ' · ' : ''}{WM.throughAcp}</span>{/if}</span>
      </span>
    {:else}
      <b class="ell bidi anb">{a.name}</b>{#if a.bot}<BotLabel />{/if}<AgentState agent={a} />
      {#if a.installed && a.version}<span class="vs num">{a.version}</span>{/if}
      {#if acp}<span class="athru" data-tip={WM.throughAcpTip(a.name)}>{WM.throughAcp}</span>{/if}
      {#if setup}<AgentFix agent={a} place="more" />{/if}
    {/if}
    <span class="sp"></span>
    {#if ready && left !== null}<AgentLeft agentId={a.id} bar={!touch} />{:else if firstRun && !a.bot}<span class="afr">{W9.afterFirstRun}</span>{/if}
  </div>
  {#if plan}<p class="aplan ell" data-tip={WR12A.planTip(a.name)}><span class="sr">{WR12A.planIs}</span>{plan}</p>{/if}
  <AgentKeyLine agent={a} />

  {#if !touch}
    {#if a.installed && a.problem !== 'not-signed-in'}
      <div class="fl am">
        <span class="ams ell" data-tip={names.length > MAX ? names.join(', ') : undefined}>{a.models.length ? modelsLine : W9.noModels}</span>
        <span class="sp"></span>
        {#if showStarts && s}
          <span class="ast">{W9.startsOn}</span>
          {#if a.models.length}
            <PickRow label={WS.model} menuLabel="{WS.startsOn}: {WS.model}" value={modelValue} rowCls="inl" options={modelOpts} chosen={model ?? ''} onPick={(id) => setSettings(app, { defaultModels: { [a.id]: id } })} />
          {/if}
          {#if efforts.length}
            <PickRow label={WS.effort} menuLabel="{WS.startsOn}: {WS.effort}" value={effortValue} rowCls="inl" options={effortOpts} chosen={effort ?? ''} onPick={(id) => setSettings(app, { defaultEfforts: { [a.id]: id } })} />
          {/if}
        {/if}
      </div>
    {/if}
  {:else if a.installed && a.problem !== 'not-signed-in'}
    <p class="ams pms">{a.models.length ? modelsLine : W9.noModels}</p>
  {/if}

  {#if missing}<AgentMissing agent={a} />{/if}
  {#if setup}<AgentFix agent={a} />{/if}
  {#if a.installed && a.problem === 'not-signed-in' && !ownSignIn}
    {#if a.signIn}
      <div class="cmd sgn">
        <span class="cm mono wrap">{a.signIn}</span>
        <span class="sp"></span>
        {#if !touch}<span class="sgw">{W9.runThen}</span><button class="lk k" aria-disabled={checking} onclick={again}>{W9.checkAgain}</button>{/if}
        <button class="ib sm k" aria-label={W.copyCommand} data-tip={W.copyCommand} onclick={() => app.copy(a.signIn!)}><Icon name="copy" size={14} /></button>
      </div>
      {#if touch}<p class="anote2">{W9.runThenPhone(computer)}</p>{/if}
    {:else}
      <p class="anote2">{W9.signInOwn} <button class="lk k" aria-disabled={checking} onclick={again}>{W9.checkAgain}</button></p>
    {/if}
  {/if}

  {#if lacks || told.length}
    <div class="acan" data-agent-can={a.id}>
      {#each told as l (l)}<p class="anote2 lvn"><Icon name="ban" size={13} /><span><b>{W9.atLevel(l)}</b> {a.accessNotes?.[l]}</span></p>{/each}
      {#if lacks}<p class="anote2 lks"><Icon name="info" size={13} /><span>{lacks}</span></p>{/if}
    </div>
  {/if}
  {#if a.installed}<AccessNote agent={a} card />{/if}

  {#if touch && showStarts && s}
    <div class="apk">
      {#if a.models.length}
        <PickRow label={WS.model} value={modelValue} options={modelOpts} chosen={model ?? ''} onPick={(id) => setSettings(app, { defaultModels: { [a.id]: id } })} />
      {/if}
      {#if efforts.length}
        <PickRow label={WS.effort} value={effortValue} options={effortOpts} chosen={effort ?? ''} onPick={(id) => setSettings(app, { defaultEfforts: { [a.id]: id } })} />
      {/if}
    </div>
  {/if}
  {#if touch && setup && a.installed}<div class="apk afmorep"><AgentFix agent={a} place="more" /></div>{/if}
  {@render extra?.()}
</div>
