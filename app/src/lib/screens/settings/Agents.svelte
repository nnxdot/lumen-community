<script lang="ts">
  import RefreshGlyph from '../../ui/RefreshGlyph.svelte';
  // Settings → Agents, per computer (R22, Sam's pick: proposal 1, drawings r22-agents p1-*). A computer chooser (This
  // computer by default; agents-there/MachineChooser.svelte), what it has ("10 agents · 2 updates · 1 to sign in"),
  // Check again, Update all and Add ▾; then one row per agent there (agents-there/AgentLine.svelte), the agents it
  // lacks folded into one line, and an agent's own page (agents-there/AgentPage.svelte) with everything today's rows
  // carried: plan, limit, models and what a new thread starts on, access notes, environment, program, other accounts
  // (instances `claude~work`, each its own row and page), ACP agents, Remove. Another computer of the set is read and
  // changed through the engine this app talks to, by its machine id (SET.md, "One door"); an offline one shows its
  // list as it last said, read only, with when it was seen.
  import './icons-r5';
  // The Add menu's ACP agent key (round 23, lane themes: it named `plug`, an icon no table has, and drew nothing).
  import '../../tools/icons-tools';
  import './r9.css';
  import './add-agent.css';
  import '../../agents-there/agentsview.css';
  import { DropdownMenu } from 'bits-ui';
  import SetAsk from './SetAsk.svelte';
  import { agentFix, onAgentJob } from '../../state/agent-jobs.svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import type * as P from '../../protocol/types';
  import { WS } from '../../words-settings';
  import { W9 } from './words-r9';
  import { setAcpIcon } from '../../ui/acp-icons.svelte';
  import { acpRemove, setSettings, type EngineAbout } from '../../state/settings';
  import { WAG } from './words-add-agent';
  import { forgetMissingPlans } from '../../state/agent-missing.svelte';
  import { setOn, type On } from '../../agents-there/on';
  import { callOn, load, machinesOf, onId, there, applyAll, allUpdates } from '../../agents-there/store.svelte';
  import { jobKey } from '../../state/agent-jobs.svelte';
  import { summaryOf } from '../../agents-there/rules';
  import { WAV } from '../../agents-there/words-agentsview';
  import MachineChooser from '../../agents-there/MachineChooser.svelte';
  import AgentLine from '../../agents-there/AgentLine.svelte';
  import AgentPage from '../../agents-there/AgentPage.svelte';
  import { age } from '../../time';
  import { agentsWant } from '../../agents-there/want.svelte';

  let { about }: { about: EngineAbout | null } = $props();
  const app = useApp();
  const st = there(app);
  const all = $derived(machinesOf(app));
  // Round 26: Cloud's Open shows a server's own agents.
  const wanted = agentsWant.machine;
  agentsWant.machine = null;
  let chosen = $state(wanted && machinesOf(app).some((m) => m.id === wanted) ? wanted : (machinesOf(app)[0]?.id ?? ''));
  const machine = $derived(all.find((m) => m.id === chosen) ?? all[0]);
  const other = $derived(onId(app, machine?.id));
  const data = $derived(other ? st.by[other] : undefined);
  const readOnly = $derived(!!other && (!machine?.online || !!data?.cached));
  const agents = $derived(other ? (data?.agents ?? []) : app.agents);
  // Another computer's settings, instances and ACP entries come with its page (settings.get by its machine id).
  let localInst = $state<P.AgentInstance[]>([]);
  $effect(() => {
    localInst = about?.instances ?? [];
  });
  const settings = $derived(other ? data?.settings : app.settings);
  const acp = $derived(other ? (data?.acp ?? []) : (about?.acp ?? []));
  const instances = $derived(other ? (data?.instances ?? []) : localInst);
  $effect(() => {
    if (other) void load(app, other, true);
  });

  // What the pieces this view is built from read: the computer shown (on.ts).
  const on: On = {
    get machineId() {
      return other;
    },
    get name() {
      return machine?.name ?? '';
    },
    agents: () => agents,
    readOnly: () => readOnly,
    call: (method, params) => callOn(app, other, method, params),
    key: (agentId) => jobKey(other, agentId),
  };
  setOn(on);

  const sum = $derived(summaryOf(agents));
  const ups = $derived(allUpdates(app).groups.filter((g) => g.machine.id === machine?.id));
  const upCount = $derived(ups.reduce((n, g) => n + g.items.filter((i) => i.kind === 'agent').length, 0));
  let page = $state<string | null>(null);
  const shown = $derived(page ? agents.find((a) => a.id === page) : undefined);
  $effect(() => {
    void chosen;
    page = null;
  });

  let checking = $state(false);
  async function again() {
    checking = true;
    forgetMissingPlans(app);
    try {
      await callOn(app, other, 'agents.refresh', {});
      // `agent.checkLatest` (the `updates` lane): the newest version of each, read now; an engine without it says no.
      void callOn(app, other, 'agent.checkLatest' as P.Method, {} as never).catch(() => {});
      if (other) setTimeout(() => void load(app, other, true), 600);
      app.say(WS.checking);
    } catch (e) {
      app.fail(e);
    } finally {
      checking = false;
    }
  }
  async function reread() {
    try {
      if (other) return void load(app, other, true);
      const r = await app.engine.call('settings.get', {});
      localInst = r.instances ?? [];
    } catch {
      /* the next open reads them */
    }
  }
  async function setOnThere(p: P.SettingsSetParams) {
    if (!other) return void setSettings(app, p);
    try {
      const r = await callOn(app, other, 'settings.set', p);
      st.by = { ...st.by, [other]: { ...st.by[other], settings: r.settings } };
      app.say(WS.saved);
    } catch (e) {
      app.fail(e);
    }
  }
  // AGENTSETUP.md: the jobs a device opening this page late has missed, on the computer shown.
  $effect(() => {
    if (!app.has('agent-setup')) return;
    const id = other;
    void callOn(app, id, 'agent.jobs', {}).then((r) => r.jobs.forEach((j) => onAgentJob(id && !j.machineId ? { ...j, machineId: id } : j)), () => {});
  });
  let adding = $state(false);
  let section = $state<'account'|'acp'|'custom'>('account');
  let addEdit = $state<{ kind: 'instance'; base: string; id?: string } | null>(null);
  function openAdd(edit: { kind: 'instance'; base: string; id?: string } | null = null, entry: typeof section = 'account') {
    section = entry;
    addEdit = edit;
    adding = true;
  }
  let removing = $state<{ kind: 'acp' | 'instance'; id: string; name: string } | null>(null);
  let removeOpen = $state(false);
  async function remove(r: { kind: 'acp' | 'instance'; id: string; name: string }) {
    page = null;
    if (r.kind === 'acp') {
      if (await acpRemove(app, r.id, r.name, other)) {
        setAcpIcon('acp:' + r.id, '');
        void reread();
      }
      return;
    }
    try {
      await callOn(app, other, 'instance.remove', { id: r.id });
      app.say(WAG.removed(r.name));
      void reread();
    } catch (e) {
      if (e instanceof Error && 'code' in e && (e as { code: string }).code === 'conflict') app.warn(WS.acpBusy(r.name));
      else app.fail(e);
    }
  }
  const installOn = (agentId: string) => (agentFix.open = { agentId, kind: 'install', ...(other ? { machineId: other } : {}) });
  const seen = $derived(data?.seenAt ? age(data.seenAt, app.minute) : '');
  const touch = $derived(app.layout !== 'computer');
</script>

{#if shown && machine}
  <AgentPage agent={shown} all={agents} {settings} {acp} {instances} computer={machine.name} {readOnly} onBack={() => (page = null)} onOpen={(id) => (page = id)} onSet={setOnThere} onAdd={openAdd} onRemove={(kind, id, name) => { removing = { kind, id, name }; removeOpen = true; }} />
{:else}
  <div class="avh" class:phone={touch}>
    <MachineChooser {chosen} onPick={(id) => (chosen = id)} />
    {#if !touch}
      <span class="avh-sum ell">{WAV.agents(sum.agents)}{#if sum.updates}<span class="avc-u">{' · '}{WAV.updates(sum.updates)}</span>{/if}{#if sum.signIn}<span class="avc-s">{' · '}{WAV.toSignIn(sum.signIn)}</span>{/if}</span>
      <span class="sp"></span>
      <button class="btn out k" aria-disabled={checking || readOnly} onclick={() => !readOnly && again()}><RefreshGlyph busy={checking} size={15} />{WAV.checkAgain}</button>
    {/if}
    <div class="avh-keys">
      {#if upCount && !readOnly}<button class="btn out k" disabled={st.applying} onclick={() => applyAll(app, ups.map((g) => ({ ...g, items: g.items.filter((i) => i.kind === 'agent') })))}><Icon name="s9a-up" size={15} />{WAV.updateAll}<b class="avh-n num">{upCount}</b></button>{/if}
      {#if !readOnly}
        <Menu label={WAV.add} cls="btn out k avh-add" align="end">
          {#snippet button()}<Icon name="plus" size={15} />{WAV.add}{#if !touch}<Icon name="chevron-down" size={14} />{/if}{/snippet}
          {#if sum.missing.length && app.has('agent-setup')}
            <DropdownMenu.Group>
              <DropdownMenu.GroupHeading class="pgh">{WAV.installOn(machine?.name ?? '')}</DropdownMenu.GroupHeading>
              {#each sum.missing as m (m.id)}
                <DropdownMenu.Item class="pi" onSelect={() => installOn(m.id)}><AgentPic agentId={m.id} size={15} face="conv" />{m.name}</DropdownMenu.Item>
              {/each}
            </DropdownMenu.Group>
            <DropdownMenu.Separator class="sepr" />
          {/if}
          <DropdownMenu.Item class="pi" data-find={WS.acpHead} onSelect={() => openAdd()}><Icon name="users" size={15} /><span class="agent-purpose"><b>{WAV.anotherAccount}</b><small>Sign in with another identity</small></span></DropdownMenu.Item>
          <DropdownMenu.Item class="pi" onSelect={() => openAdd(null, 'acp')}><Icon name="tl-plug"  size={15} /><span class="agent-purpose"><b>{WAV.acpAgent}</b><small>Connect an agent using ACP</small></span></DropdownMenu.Item>
          <DropdownMenu.Item class="pi" onSelect={() => openAdd(null, 'custom')}><Icon name="pencil"  size={15} /><span class="agent-purpose"><b>{WAV.custom}</b><small>Set up a command manually</small></span></DropdownMenu.Item>
        </Menu>
      {/if}
    </div>
  </div>
  {#if readOnly && machine}
    <p class="avh-off" role="status"><Icon name="info" size={14} /><span>{seen ? WAV.offlineNote(machine.name, seen) : WAV.offlineNoWhen(machine.name)}</span></p>
  {:else if data?.failed && !data.agents.length && machine}
    <p class="avh-off" role="status"><Icon name="info" size={14} /><span>{WAV.readFailed(machine.name)}</span><button class="lk k" onclick={() => other && load(app, other, true)}>{WAV.tryAgain}</button></p>
  {/if}

  <h4 class="hd">Configured on {machine?.name || app.machineName || 'this computer'}</h4>
  <div class="avlist" class:phone={touch}>
    {#each agents.filter((a) => a.installed || a.problem === 'not-here' || (a.id.startsWith('acp:') || !!a.base)) as a (a.id)}
      <AgentLine agent={a} all={agents} cached={readOnly} onOpen={() => (page = a.id)} />
    {:else}
      <div class="emptybox">{other && !data ? WAV.reading : W9.noAgents}</div>
    {/each}
  </div>
  {#if sum.missing.length && machine}
    <h4 class="hd">{app.has('agent-setup') ? 'Available to install' : 'Not installed'}</h4>
    <p class="avh-miss">{WAV.notOn(machine.self && !app.client ? WAV.thisComputer.toLowerCase() : machine.name, sum.missing.map((m) => m.name).join(', '))}{#if !readOnly}{' '}{WAV.addInstalls}{/if}</p>
  {/if}
{/if}

{#if adding}
  {#await import('./AddAgent.svelte') then M}<M.default bind:open={adding} {acp} {instances} edit={addEdit} {section} onChanged={reread} />{/await}
{/if}

<SetAsk bind:open={removeOpen} title={WAG.removeAsk(removing?.name ?? '')} text={removing?.kind === 'acp' ? WS.acpRemoveText : WAG.removeText} yes={WS.acpRemove} kind="danger" onYes={() => { const r = removing; removeOpen = false; if (r) void remove(r); }} />

{#if agentFix.open}
  {#key agentFix.open.agentId + agentFix.open.kind + (agentFix.open.machineId ?? '')}{#await import('./AgentFlow.svelte') then M}<M.default agentId={agentFix.open.agentId} kind={agentFix.open.kind} machineId={agentFix.open.machineId} />{/await}{/key}
{/if}
