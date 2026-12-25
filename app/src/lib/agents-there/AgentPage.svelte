<script lang="ts">
  import AcpIconPicker from '../screens/settings/AcpIconPicker.svelte';
  import { acpIcon, setAcpIcon } from '../ui/acp-icons.svelte';
  // R22 (drawing r22-agents p1-edit): one agent on one computer, a page within Settings with a back key to the
  // computer. Head: its mark, name, state, version (from → to) and Update to … (or "Update on its website"). Then
  // Account (signed in and its plan, the limit, its other accounts with Add another…; another account's own folder and
  // program with Change…; an ACP agent's command and bot tick), "A new thread on <computer> starts on" (Model and
  // Effort), what Lumen can hold it to, and On <computer> (Environment, Program, Updates, Remove). Every change goes to
  // that computer (SET.md, "One door"); an offline computer's page reads only.
  import { useApp } from '../state/context';
  import AgentPic from '../ui/AgentPic.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import Icon from '../ui/Icon.svelte';
  import AccessNote from '../ui/AccessNote.svelte';
  import type { Agent, AcpAgent, AgentInstance, Settings } from '../protocol/types';
  import type * as P from '../protocol/types';
  import AgentState from '../screens/settings/AgentState.svelte';
  import AgentLeft from '../screens/settings/AgentLeft.svelte';
  import AgentFix from '../screens/settings/AgentFix.svelte';
  import AgentMissing from '../screens/settings/AgentMissing.svelte';
  import AgentEnvPart from '../screens/settings/AgentEnvPart.svelte';
  import PickRow from '../screens/settings/PickRow.svelte';
  import { leftOf } from '../screens/settings/left';
  import { W9 } from '../screens/settings/words-r9';
  import { W14S } from '../screens/settings/words-r14-set';
  import { SITES } from '../screens/settings/words-missing';
  import { effortsOf, modelLabel, unaskedLevels } from '../agents-a';
  import { modelName as nameOf } from '../models-r12';
  import { agentFix, agentJobs } from '../state/agent-jobs.svelte';
  import { openLink } from '../state/link';
  import { useOn } from './on';
  import { WAV } from './words-agentsview';
  import { newer, onWebsite, updatable, ux } from './rules';
  import { applyUpdate } from './store.svelte';
  import { INSTANCE_BASES } from '../screens/settings/acp-known';
  import ProgramRow from './ProgramRow.svelte';
  import './agentsview-r26.css';

  let {
    agent: a,
    all,
    settings,
    acp,
    instances,
    computer,
    readOnly,
    onBack,
    onOpen,
    onSet,
    onAdd,
    onRemove,
  }: {
    agent: Agent;
    all: Agent[];
    settings: Settings | null | undefined;
    acp: AcpAgent[];
    instances: AgentInstance[];
    computer: string;
    readOnly: boolean;
    onBack: () => void;
    onOpen: (id: string) => void;
    onSet: (p: P.SettingsSetParams) => void;
    onAdd: (edit: { kind: 'instance'; base: string; id?: string } | null) => void;
    onRemove: (kind: 'acp' | 'instance', id: string, name: string) => void;
  } = $props();
  const app = useApp();
  const on = useOn(app);
  const touch = $derived(app.layout !== 'computer');
  const job = $derived(agentJobs.get(on.key(a.id)));
  const working = $derived(job?.state === 'working');
  const base = $derived(a.base ? all.find((x) => x.id === a.base) : undefined);
  const to = $derived(newer(base ?? a));
  const others = $derived(all.filter((x) => x.id !== a.id && (x.base === (a.base ?? a.id) || x.id === a.base)));
  const conf = $derived(a.id.startsWith('acp:') ? acp.find((x) => `acp:${x.id}` === a.id) : undefined);
  const inst = $derived(a.base ? instances.find((x) => x.id === a.id) : undefined);
  const known = $derived(['claude', 'codex', 'cursor', 'opencode', 'antigravity', 'muse', 'devin', 'pi'].includes(a.base ?? a.id));
  const signs = $derived(['claude', 'codex', 'cursor', 'muse', 'devin'].includes(a.base ?? a.id));
  const left = $derived(on.machineId ? null : leftOf(app.usage, a.id));
  const site = $derived(SITES[a.base ?? a.id] ?? '');
  const tilde = (p: string) => p.replace(/^\/(Users|home)\/[^/]+/, '~').replace(/^[A-Za-z]:\\Users\\[^\\]+/, '~');
  // Starts on: as AgentRow did, from that computer's settings.
  const model = $derived(settings?.defaultModels[a.id]);
  const effort = $derived(settings?.defaultEfforts[a.id]);
  const mName = (id?: string) => {
    const m = id ? a.models.find((x) => x.id === id) : undefined;
    return m ? nameOf(m) : id;
  };
  const own = $derived(a.defaultModel ? mName(a.defaultModel) : undefined);
  const efforts = $derived(effortsOf(a, model));
  const modelOpts = $derived([{ id: '', label: W14S.byDefault, ...(own ? { sub: own } : {}) }, ...a.models.map((m) => ({ id: m.id, label: modelLabel(m, a.models) }))]);
  const effortWord = (x: string) => x[0].toUpperCase() + x.slice(1);
  const effortOpts = $derived([{ id: '', label: W14S.defaultShort }, ...efforts.map((x) => ({ id: x, label: effortWord(x) }))]);

  const lacks = $derived(app.has('access-notes') && a.can && a.installed && a.id !== 'fake' ? W9.missingControls(a.can) : []);
  const told = $derived(app.has('access-notes') && a.installed ? (['plan', 'acceptEdits', 'auto', 'fullAccess'] as const).filter((l) => a.accessNotes?.[l]) : []);
  const fix = (kind: 'update' | 'signIn' | 'path') => (agentFix.open = { agentId: a.id, kind, ...(on.machineId ? { machineId: on.machineId } : {}) });
  // Updates: By itself (the `updates` lane's `agent.autoUpdate`), read as optional until it is there.
  const auto = $derived(ux(base ?? a).autoUpdate);
  async function setAuto(id: string) {
    try {
      await on.call('agent.autoUpdate' as P.Method, { id: (base ?? a).id, on: id === 'auto' } as never);
      void on.call('agents.refresh', {}).catch(() => {});
    } catch (e) {
      app.fail(e);
    }
  }
  async function markBot(c: AcpAgent, yes: boolean) {
    try {
      await on.call('acp.put', { id: c.id, ...(c.name ? { name: c.name } : {}), command: c.command, arguments: c.arguments, bot: yes });
    } catch (e) {
      app.fail(e);
    }
  }
</script>

<div class="avp" class:phone={touch} data-agent-page={a.id}>
  <div class="avp-head">
    <button class="btn out k avp-back" aria-label={WAV.back(computer)} onclick={onBack}><Icon name="chevron-left" size={15} /><span class="ell">{computer}</span></button>
    {#if !touch}<span class="avp-sl" aria-hidden="true">/</span>{/if}
    <span class="avp-mk" aria-hidden="true"><AgentPic agentId={a.id} size={20} face="conv" /></span>
    <b class="avp-nm ell bidi">{a.name}</b>{#if a.bot}<BotLabel />{/if}{#if !readOnly}<AgentState agent={a} />{/if}
    {#if a.version && !touch}<span class="num avp-v">{a.version}{#if to}<span class="avl-ar">{' → '}</span><b class="avl-to">{to}</b>{/if}</span>{/if}
    <span class="sp"></span>
    {#if !readOnly && !working && !touch}
      {#if updatable(a)}<button class="btn out k" onclick={() => applyUpdate(app, { key: '', machineId: on.machineId ?? '', kind: 'agent', agentId: a.id, name: a.name })}><Icon name="s9a-up" size={15} />{WAV.updateTo(to ?? '')}</button>
      {:else if onWebsite(a) && site}<button class="lk k" data-tip={WAV.onWebsiteTip(a.name)} onclick={() => openLink(site)}>{WAV.onWebsite}<Icon name="external-link" size={13} /></button>{/if}
    {/if}
  </div>
  {#if touch && a.version}
    <p class="avp-vline num">{a.version}{#if to}<span class="avl-ar">{' → '}</span><b class="avl-to">{to}</b>{/if}</p>
    {#if !readOnly && !working}
      {#if updatable(a)}<button class="btn out k avp-wide" onclick={() => applyUpdate(app, { key: '', machineId: on.machineId ?? '', kind: 'agent', agentId: a.id, name: a.name })}><Icon name="s9a-up" size={15} />{WAV.updateTo(to ?? '')}</button>
      {:else if onWebsite(a) && site}<button class="btn out k avp-wide" onclick={() => openLink(site)}>{WAV.onWebsite}<Icon name="external-link" size={13} /></button>{/if}
    {/if}
  {/if}

  {#if !a.installed && !readOnly}<AgentMissing agent={a} />{/if}
  {#if !readOnly}<div class="avp-fix"><AgentFix agent={a} /></div>{/if}

  <h5 class="avp-h"><Icon name="user" size={16} />{WAV.account}</h5>
  <div class="avp-card">
    <div class="avp-r">
      <span class="avp-l">{a.plan && a.problem !== 'not-signed-in' ? 'Plan' : 'Sign-in status'}</span>
      <span class="avp-val ell" class:avp-ok={a.installed && !a.problem}>{a.problem === 'not-signed-in' ? WAV.signedOut : a.plan ?? (a.apiKey ? `${WAV.apiKey} · ${a.apiKey.name}` : a.installed ? WAV.signedIn : '—')}</span>
      {#if !readOnly && a.installed && signs && a.problem !== 'not-signed-in' && !working}<button class="lk k" onclick={() => fix('signIn')}>{WAV.signInAgain}</button>{/if}
    </div>
    {#if left !== null}<div class="avp-r"><span class="avp-l">{WAV.limit}</span><span class="avp-val"><AgentLeft agentId={a.id} bar={false} /></span></div>{/if}
    {#if !a.bot && !conf && (INSTANCE_BASES.includes(a.base ?? a.id))}
      <div class="avp-r">
        <span class="avp-l">{WAV.otherAccounts}</span>
        <span class="avp-val avp-links">
          {#each others as o, i (o.id)}{#if i}<span class="avp-dot">{' · '}</span>{/if}<button class="lk k" onclick={() => onOpen(o.id)}>{o.name}</button>{:else}<span class="quiet">{WAV.none}</span>{/each}
        </span>
        {#if !readOnly}<button class="lk k" onclick={() => onAdd({ kind: 'instance', base: a.base ?? a.id })}>{WAV.addAnother}</button>{/if}
      </div>
    {/if}
    {#if inst}
      <div class="avp-r"><span class="avp-l">{WAV.folder}</span><span class="avp-val mono ell">{tilde(inst.home)}</span>{#if !readOnly}<button class="lk k" onclick={() => onAdd({ kind: 'instance', base: inst.base, id: inst.id })}>{WAV.change}</button>{/if}</div>
    {/if}
    {#if conf}
      {#if !conf.bot && !readOnly}
        {#key a.id}
          <div class="avp-r">
            <AcpIconPicker icon={acpIcon(a.id)} onPick={url => {
              if (!setAcpIcon(a.id, url)) app.warn('Could not save the icon on this device.');
            }} />
          </div>
        {/key}
      {/if}
      <div class="avp-r"><span class="avp-l">{WAV.command}</span><span class="avp-val mono ell">{[conf.command, ...conf.arguments].join(' ')}</span></div>
      {#if app.has('project-icons') && !readOnly}
        <div class="avp-r"><label class="tick"><input type="checkbox" checked={!!conf.bot} onchange={(ev) => markBot(conf, (ev.currentTarget as HTMLInputElement).checked)} />{WAV.isBot}</label></div>
      {/if}
    {/if}
  </div>

  {#if settings && a.installed && (a.models.length || efforts.length) && a.problem !== 'not-signed-in'}
    <h5 class="avp-h"><Icon name="settings" size={16} />{WAV.startsOn(computer)}</h5>
    <div class="avp-card avp-picks" class:ro={readOnly}>
      {#if a.models.length}<PickRow label={WAV.model} value={mName(model) ?? own ?? W14S.defaultModel} options={modelOpts} chosen={model ?? ''} onPick={(id) => onSet({ defaultModels: { [a.id]: id } })} />{/if}
      {#if efforts.length}<PickRow label={WAV.effort} value={effort ? effortWord(effort) : W14S.defaultShort} options={effortOpts} chosen={effort ?? ''} onPick={(id) => onSet({ defaultEfforts: { [a.id]: id } })} />{/if}
    </div>
  {/if}

  {#if a.installed && (lacks.length || told.length || unaskedLevels(a))}
    <h5 class="avp-h"><Icon name="shield" size={16} />{WAV.holdTo}</h5>
    <div class="avp-card avp-hold">
      {#each told as l (l)}<p class="anote2 lvn"><Icon name="ban" size={13} /><span><b>{W9.atLevel(l)}</b> {a.accessNotes?.[l]}</span></p>{/each}
      {#if lacks.length}
        <div class="avp-missing">
          <span>Unavailable in Lumen</span>
          <ul>{#each lacks as item (item)}<li>{item}</li>{/each}</ul>
        </div>
      {/if}
      <AccessNote agent={a} card />
    </div>
  {/if}

  {#if !a.bot}
    <h5 class="avp-h"><Icon name="monitor" size={16} />{on.machineId ? WAV.onThis(computer) : WAV.onThisComputer}</h5>
    <div class="avp-card">
      {#if !readOnly}<div class="avp-env"><AgentEnvPart agent={a} /></div>{/if}
      {#if known && !a.base}
        <ProgramRow agent={a} {inst} {computer} {readOnly} onChoose={() => fix('path')} />
      {/if}
      {#if known && a.installed && auto !== undefined}
        <PickRow label={WAV.updates_} value={auto ? WAV.byItself : WAV.byHand} quiet={auto && !touch ? WAV.byItselfSub : undefined} options={[{ id: 'auto', label: WAV.byItself, sub: WAV.byItselfSub }, { id: 'hand', label: WAV.byHand }]} chosen={auto ? 'auto' : 'hand'} onPick={(id) => void setAuto(id)} />
      {/if}
      {#if !readOnly && (inst || conf)}
        <div class="avp-r"><span class="sp"></span><button class="lk red k" onclick={() => (inst ? onRemove('instance', inst.id, inst.name) : conf && onRemove('acp', conf.id, conf.name ?? conf.id))}>{WAV.remove}</button></div>
      {/if}
    </div>
  {/if}
</div>
