<script lang="ts">
  import { WI } from '../../words-inbox';
  import './icons-r9';
  import './r9.css';
  import { useApp } from '../../state/context';
  import AgentPic from '../../ui/AgentPic.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { ACCESS_LEVELS, type Access, type Agent } from '../../protocol/types';
  import { ACCESS_WHAT, accessName } from '../../words';
  import { WS } from '../../words-settings';
  import { W9 } from './words-r9';
  import { WSH } from './words-r23s-shell';
  import { setSettings } from '../../state/settings';
  import { ACCESS_LOOK } from '../../ui/AccessChip.svelte';
  import ModelMenu from '../compose/ModelMenu.svelte';
  import { effortLevels, keptEffort } from '../compose/effort-key';
  import { offered } from '../../state/machine-agents.svelte';
  import { options, setOption, aiLabel, aiHint } from '../compose/writing-options.svelte';
  import { effortName } from '../../words-compose';
  import LinksRow from '../../preview/LinksRow.svelte';
  import ThreadFields from './ThreadFields.svelte';
  import ArchiveSetting from '../ArchiveSetting.svelte';
  import ReadyOpensRow from './ReadyOpensRow.svelte';
  import SpentRow from './SpentRow.svelte';
  import WebPicturesRow from './WebPicturesRow.svelte';
  import VoiceSlot from '../../voice/Slot.svelte';
  import PickRow, { type Pick } from './PickRow.svelte';
  import { hideNow, setHide } from './prefs-r9';
  // The composer's own stylesheet holds its model menu's look: added as the app adds it (state/lazy.svelte.ts), once.
  import composeCss from '../compose/compose.css?url';
  import './thread-prefs.css';
  import { WR26S } from '../../words-r26-settings';

  let { section }: { section: 'threads' | 'conversations' | 'voice' } = $props();
  const app = useApp();
  $effect(() => {
    if (section !== 'conversations' || document.querySelector(`link[rel=stylesheet][href="${composeCss}"]`)) return;
    const l = document.createElement('link');
    l.rel = 'stylesheet';
    l.href = composeCss;
    document.head.append(l);
  });
  const s = $derived(app.settings);
  const ready = (a?: Agent) => !!a && a.installed && !a.problem && !a.checking;
  const picked = $derived(app.agent(s?.defaultAgent));
  const chosenAgent = $derived(!!s?.defaultAgent && ready(picked));
  const agent = $derived(chosenAgent ? picked : app.agents.find((a) => ready(a) && !a.bot && a.id !== 'fake') ?? app.agents.find((a) => ready(a)));
  const model = $derived(agent ? s?.defaultModels[agent.id] : undefined);
  const effort = $derived(agent ? s?.defaultEfforts[agent.id] : undefined);
  const modelShown = $derived(agent ? app.modelName(agent.id, model ?? agent.defaultModel) : undefined);
  const agentOptions = $derived<Pick[]>([
    { id: '', label: WSH.firstReady, sub: !chosenAgent ? agent?.name : undefined },
    ...offered(app.agents).map(a => ({ id: a.id, label: a.name, agentId: a.id, disabled: !ready(a) })),
  ]);
  const levels = $derived(effortLevels(agent, model));
  const efforts = $derived([{ id: '', label: 'Auto' }, ...levels.map(id => ({ id, label: effortName(id) }))]);
  function pickModel(id: string) {
    if (!agent) return;
    const kept = keptEffort(effort, levels, effortLevels(agent, id || undefined));
    void setSettings(app, {
      defaultModels: { [agent.id]: id },
      ...(kept !== undefined && { defaultEfforts: { [agent.id]: kept } }),
    });
  }
  const writing = [
    ['undo', 'Undo send', 'Hold messages for 5 seconds'],
    ['predict', 'Suggest a follow-up', ''],
    ['aiPredict', aiLabel, aiHint],
    ['rich', 'Live Markdown preview', ''],
  ] as const;
  const local = $derived(!app.client);
  const canWorktree = $derived(app.has('worktrees'));
  const access = $derived<Access>(s?.defaultAccess ?? 'acceptEdits');

  const helperAt = $derived(s?.helperAccess ?? '');
  const accessOptions = $derived<Pick[]>(ACCESS_LEVELS.map(a => {
    const disabled = a === 'fullAccess' && !local;
    return { id: a, label: accessName(a), icon: ACCESS_LOOK[a].icon, disabled, sub: disabled ? WS.fullAtComputer : ACCESS_WHAT[a] };
  }));
  const helperOptions = $derived([{ id: '', label: WR26S.asAgentAsks, sub: WR26S.asAgentAsksSub }, ...accessOptions]);
  function pickAccess(id: string, helper: boolean) {
    if (id === 'fullAccess' && !local) return;
    if (helper) void setSettings(app, { helperAccess: id as Access | '' });
    else if (id) void setSettings(app, { defaultAccess: id as Access });
  }

  const runsOpts = $derived<Pick[]>([
    { id: 'folder', label: 'Project folder', sub: W9.runsHelp.folder },
    { id: 'worktree', label: 'Worktree', sub: canWorktree ? W9.runsHelp.worktree : WS.noWorktrees, disabled: !canWorktree },
  ]);
  const runs = $derived(s?.defaultWorktree ? 'worktree' : 'folder');
  function pickRuns(id: string) {
    if (id === 'worktree' && !canWorktree) return;
    void setSettings(app, { defaultWorktree: id === 'worktree' });
  }
  let hide = $state(hideNow());
  function toggleHide() {
    hide = !hide;
    void setHide(hide).then(() => hide && app.say(W9.hideOnSay));
  }
</script>

<div class="thread-prefs">
  {#if section === 'threads'}
    <h4 class="hd">Inbox &amp; review</h4>
    <div class="card prefs-card ylcard">
      <ReadyOpensRow bare />
      <ArchiveSetting bare />
    </div>
  {:else if section === 'voice'}
    <VoiceSlot part="settings" />
  {:else}
  {#if s}
    <h4 class="hd">{WSH.startsWith}</h4>
    <div class="card prefs-card">
      {#if agent}
        <PickRow label={WS.agent} rowCls="agent-pref" options={agentOptions} chosen={chosenAgent ? agent.id : ''} value={chosenAgent ? agent.name : 'Auto · ' + agent.name}
          onPick={id => setSettings(app, { defaultAgent: id })}>
          {#snippet labelIcon()}<AgentPic agentId={agent.id} size={17} />{/snippet}
        </PickRow>
        <div class="srow pkrow model-pref" data-find={WS.model}>
          <span class="sl">{WS.model}</span>
          {#key agent.id}
            <ModelMenu agentId={agent.id} {model} side="bottom" label={'Model · ' + (modelShown || 'Default')} cls="thagk k" onModel={pickModel}>
              {#snippet button()}<span class="ell bidi">{modelShown || 'Default'}</span><Icon name="chevron-down" size={14} />{/snippet}
            </ModelMenu>
          {/key}
        </div>
        {#if levels.length}
          <PickRow label={WS.effort} value={effort ? effortName(effort) : 'Auto'} chosen={effort ?? ''} options={efforts}
            onPick={id => setSettings(app, { defaultEfforts: { [agent.id]: id } })} />
        {/if}
      {:else}
        <div class="fl">{WSH.noneReady}</div>
      {/if}
      <PickRow label={WSH.worksIn} value={runsOpts.find(r => r.id === runs)!.label} options={runsOpts} chosen={runs} onPick={pickRuns} />
      {#if app.has('thread-names')}
        <button class="fl sw k" role="switch" data-set="name-threads" aria-checked={s.nameThreads !== false} onclick={() => setSettings(app, { nameThreads: s.nameThreads === false })}>
          <span class="bx" class:on={s.nameThreads !== false}></span>
          <span class="swt"><b>{WI.nameThreads}</b></span>
        </button>
      {/if}
    </div>

    {#if app.has('utility-models') && agent && !app.guest}
      {#key agent.id}
        {#await import('./UtilityModel.svelte') then ui}
          <ui.default {agent} />
        {/await}
      {/key}
    {/if}
    <h4 class="hd">Access</h4>
    <div class="card prefs-card">
      <PickRow label="Main thread" rowCls={'level-' + access} value={accessName(access)} chosen={access} options={accessOptions} onPick={id => pickAccess(id, false)} />
      <PickRow label="Subagents" rowCls={'level-' + helperAt} value={helperAt ? accessName(helperAt) : WR26S.asAgentAsks} chosen={helperAt} options={helperOptions} onPick={id => pickAccess(id, true)} />
      <p class="helper-limit">{access === 'plan' || access === 'acceptEdits' ? 'The main thread needs Auto or Full access to start a subagent. This setting controls the subagent’s access once started.' : 'This sets the access a subagent receives when it starts. Existing threads keep their own access.'}</p>
    </div>
  {:else}
    <div class="emptybox">{WS.notRead}</div>
  {/if}

  <h4 class="hd">Composer</h4>
  <div class="card prefs-card">
    {#each writing as [key, title, description]}
      <button class="fl sw k" role="switch" aria-checked={options[key]} onclick={() => setOption(key, !options[key])}>
        <span class="bx" class:on={options[key]}></span>
        <span class="swt"><b>{title}</b>{#if description}<span class="pref-note">{description}</span>{/if}</span>
      </button>
    {/each}
  </div>

  <ThreadFields />

  <h4 class="hd">Reading &amp; privacy</h4>
  <div class="card prefs-card">
    <SpentRow bare />
    <LinksRow bare />
    <WebPicturesRow />
    <button class="fl sw k hiderow" role="switch" aria-checked={hide} onclick={toggleHide}>
      <span class="bx" class:on={hide}></span>
      <span class="swt"><b>{W9.hide}</b><span>{WSH.hideHelp}</span></span>
    </button>
  </div>
  {/if}
</div>

<style>
  .helper-limit {padding: 8px 14px 12px; font-size: 12.5px; color:var(--color-m1); line-height:1.45}
</style>
