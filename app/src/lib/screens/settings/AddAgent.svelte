<script lang="ts">
  // r11-more (acp-agents.png; AGENTSETUP.md, "Several of one agent"): Add an agent, as T3 Code does it. One dialog: a
  // list to pick from, then the few fields that one needs. The list: another of each agent she has (Claude Code,
  // Codex, … and each ACP agent), with its own name and its own config folder, so it signs in on its own; the agents
  // known to speak ACP, each with its command filled in and whether this computer has it; Custom… at the end, the form
  // Settings had. Opened with `edit` it changes an instance or an ACP agent already there. Loaded when first opened.
  // r12-settings: a page in Settings (SetPage.svelte), not a dialog over it.
  import AgentSetupArt from './AgentSetupArt.svelte';
  import SetPage from './SetPage.svelte';
  import { tick } from 'svelte';
  import { useApp } from '../../state/context';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import Icon from '../../ui/Icon.svelte';
  import type { AcpAgent, AgentInstance } from '../../protocol/types';
  import { EngineError } from '../../protocol/types';
  import { W } from '../../words';
  import { WS } from '../../words-settings';
  import AcpIconPicker from './AcpIconPicker.svelte';
  import { acpIcon, setAcpIcon } from '../../ui/acp-icons.svelte';
  import { acpId, acpPut, splitArgs } from '../../state/settings';
  import { KNOWN_ACP, INSTANCE_BASES, nextName, type KnownAcp } from './acp-known';
  import { WAG } from './words-add-agent';
  import './add-agent.css';
  // r13-agents: its own environment values, set as it is added (EnvRows.svelte), kept once it is there.
  import EnvRows from './EnvRows.svelte';
  import { problemOf, rowsOf, valuesOf, type EnvRow } from './agent-env';
  import { WAE } from './words-agent-env';
  import { useOn } from '../../agents-there/on';

  type Form =
    | { kind: 'instance'; base: string; id?: string }
    | { kind: 'acp'; known?: KnownAcp; id?: string; again?: boolean };
  let {
    open = $bindable(false),
    acp,
    instances,
    edit = null,
    section = 'acp',
    onChanged,
  }: { open?: boolean; acp: AcpAgent[]; instances: AgentInstance[]; section?: 'account'|'acp'|'custom'; edit?: Form | null; onChanged: () => void } = $props();
  const app = useApp();
  const on = useOn(app);
  let form = $state<Form | null>(null);
  let name = $state('');
  let icon = $state('');
  let reading = $state(false);
  let command = $state('');
  let args = $state('');
  let home = $state('');
  let program = $state('');
  let bot = $state(false);
  let busy = $state(false);
  let found = $state<Set<string> | null>(null);
  let envRows = $state<EnvRow[]>([]);
  let envTried = $state(false);
  const envOn = $derived(app.has('agent-env'));
  let root: HTMLElement | null = $state(null);

  const many = $derived(app.has('agent-instances'));
  // Another of each agent she has: the built-in ones installed here, and each ACP agent.
  const again = $derived(on.agents().filter((a) => !a.base && !a.bot && a.installed && (INSTANCE_BASES.includes(a.id) ? many && (a.id !== 'fake' || on.agents().some((x) => x.id === 'fake')) : a.id.startsWith('acp:'))));
  const taken = $derived(on.agents().map((a) => a.name));
  const listed = $derived(new Set(acp.map((x) => x.id)));

  $effect(() => {
    if (!open) return;
    form = null;
    if (edit) return void start(edit);
    if (section === 'custom') return void start({kind:'acp'});
    if (section !== 'acp') return;
    // Which of the known ones this computer has: asked once each time the list opens (the engine looks on its path).
    void on
      .call('programs.find', { names: [...new Set(KNOWN_ACP.map((k) => k.command))] })
      .then((r) => (found = new Set(r.found)), () => (found = null));
  });

  async function start(f: Form) {
    form = f;
    bot = false;
    envRows = [];
    envTried = false;
    // A copy starts with its agent's plain values (a secret is never sent back, so it is typed again).
    reading = false;
    icon = f.kind === 'acp' && f.id ? acpIcon('acp:' + f.id) : '';
    const from = f.kind === 'instance' ? f.base : f.again && f.id ? `acp:${f.id}` : null;
    if (envOn && from && !(f.kind === 'instance' && f.id))
      void on.call('agent.env', { agentId: from }).then((r) => (envRows = rowsOf(r.values.filter((v) => !v.secret))), () => {});
    if (f.kind === 'instance') {
      const was = f.id ? instances.find((x) => x.id === f.id) : undefined;
      const base = app.agent(f.base);
      name = was?.name ?? nextName(base?.name ?? f.base, taken);
      home = was?.home ?? '';
      program = was?.program ?? '';
    } else {
      const was = f.id ? acp.find((x) => x.id === f.id) : undefined;
      const k = f.known;
      name = was ? (f.again ? nextName(was.name ?? was.id, taken) : (was.name ?? was.id)) : (k?.name ?? '');
      command = was?.command ?? k?.command ?? '';
      args = (was?.arguments ?? k?.arguments ?? []).join(' ');
      bot = !!was?.bot && !f.again;
    }
    await tick();
    root?.querySelector<HTMLInputElement>('input')?.focus();
  }
  function back() {
    if (edit || section === 'custom') return void (open = false);
    form = null;
    void tick().then(() => root?.querySelector<HTMLElement>('.aar')?.focus());
  }
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const f = form;
    if (!f || busy || reading) return;
    if (!name.trim() || (f.kind === 'acp' && !command.trim())) return void app.warn(WS.acpNeedsName);
    envTried = true;
    const envBad = adding ? problemOf(envRows, WAE) : null;
    if (envBad) return void app.warn(envBad);
    busy = true;
    // The new agent's id, for its values once it is there.
    let made: string | null = null;
    try {
      if (f.kind === 'instance') {
        const r = await on.call('instance.put', {
          ...(f.id ? { id: f.id } : { base: f.base }),
          name: name.trim(),
          home: home.trim(),
          program: program.trim(),
        });
        app.say(f.id ? WS.saved : WAG.added(r.agent.name));
        if (!f.id) made = r.agent.id;
      } else {
        const id = f.id && !f.again ? f.id : acpId(f.known && !listed.has(f.known.id) ? f.known.id : name, acp.map((x) => x.id));
        const ok = await acpPut(app, { id, name: name.trim(), command: command.trim(), arguments: splitArgs(args), ...(bot && app.has('project-icons') ? { bot: true } : { bot: false }) }, on.machineId);
        if (!ok) return;
        if (!bot && !setAcpIcon('acp:' + id, icon)) app.warn('Agent saved. Could not save the icon on this device.');
        if (!(f.id && !f.again)) made = `acp:${id}`;
      }
      const values = valuesOf(envRows);
      if (made && envOn && values.length) await on.call('agent.envSet', { agentId: made, values });
      onChanged();
      open = false;
    } catch (err) {
      if (err instanceof EngineError && err.code === 'conflict') app.warn(WS.acpBusy(name));
      else app.fail(err);
    } finally {
      busy = false;
    }
  }
  const title = $derived(
    !form ? (section === 'account' ? 'Another account' : 'An ACP agent') : form.kind === 'instance' ? (form.id ? WAG.change(name) : WAG.another(app.agentName(form.base))) : form.id && !form.again ? WAG.change(name) : form.known ? form.known.name : form.again ? WAG.another(name) : 'Custom ACP agent',
  );
  const knownFound = (k: KnownAcp) => (found ? found.has(k.command) : null);
  // Adding (not changing): its environment values go in the form.
  const adding = $derived(!!form && envOn && !(form.kind === 'instance' ? form.id : form.id && !form.again));
  const envAgent = $derived(form?.kind === 'instance' ? form.base : 'acp');
</script>

{#if open}
  <SetPage {title} cls="aadlg" onClose={() => (open = false)}>
    <div class="aabody" bind:this={root}>
      {#if !form}
        <div class="aal">
          {#if section === 'account'}
            <div class="aa-intro"><AgentSetupArt mode="account" /><div><strong>Separate sign-ins</strong><p>Choose an agent to give another account its own name and settings.</p></div></div>
            <div class="aa-policy"><Icon name="info" size={16} /><span>Some providers restrict multiple accounts. Check your provider’s rules before adding another.</span></div>
            {#if !again.length}<p class="aanote">No installed agent on this computer supports another account.</p>{/if}
            <h3 class="aah" id="aa-again">Available agents</h3>
            <div class="aag aa-accounts" role="group" aria-labelledby="aa-again">
              {#each again as a (a.id)}
                <button class="aar k" aria-label={WAG.another(a.name)} onclick={() => start(a.id.startsWith('acp:') ? { kind: 'acp', id: a.id.slice(4), again: true } : { kind: 'instance', base: a.id })}>
                  <AgentIcon agentId={a.id} size={21} />
                  <span class="aan ell"><b>{a.name}</b></span>
                  <Icon name="chevron-right" size={15} class="dim" />
                </button>
              {/each}
            </div>
          {:else}
          <div class="aa-intro"><AgentSetupArt mode="acp" /><div><strong>Connect with ACP</strong><p>Choose a preset or enter your own command. You can review it before adding the agent.</p></div></div>
          <h3 class="aah" id="aa-acp">Launch presets</h3>
          <div class="aag" role="group" aria-labelledby="aa-acp">
            {#each KNOWN_ACP as k (k.id)}
              {@const here = knownFound(k)}
              <button class="aar k" data-known={k.id} onclick={() => start({ kind: 'acp', known: k })}>
                <AgentIcon agentId={'acp:' + k.id} size={21} />
                <span class="aan ell"><b>{k.name}{#if listed.has(k.id)}<span class="aaon">{WAG.listed}</span>{/if}</b><span class="mono">{[k.command, ...k.arguments].join(' ')}</span></span>
                <!-- A command of uv's runs the agent from its package: what is found is uv. -->
                <span class="aas" class:yes={here === true}>{here === null ? 'Checking…' : k.command === 'uvx' ? (here ? WAG.withUv : WAG.needsUv) : here ? WAG.found : WAG.notFound}</span>
                <Icon name="chevron-right" size={15} class="dim" />
              </button>
            {/each}
            <button class="aar k" data-known="custom" onclick={() => start({ kind: 'acp' })}>
              <span class="aac" aria-hidden="true"><Icon name="plus" size={14} /></span>
              <span class="aan ell"><b>{WAG.custom}</b><span>{WAG.customSub}</span></span>
              <Icon name="chevron-right" size={15} class="dim" />
            </button>
          </div>
          {/if}
        </div>
        <div class="row"><span class="sp"></span><button type="button" class="btn out k" onclick={() => (open = false)}>{W.cancel}</button></div>
      {:else}
        <form class="aaf" onsubmit={submit}>
          {#if form.kind === 'instance'}
            {@const vars = WAG.vars[form.base] ?? []}
            <div class="aa-intro">
              <AgentSetupArt mode="account" />
              <div><strong>{form.id ? 'Account settings' : 'A separate account'}</strong>
                <p>{form.id ? 'Choose the name and local paths for this account.' : WAG.instanceNote(app.agentName(form.base))}</p>
              </div>
            </div>
            {#if !form.id}<div class="aa-policy"><Icon name="info" size={16} /><span>Some providers restrict multiple accounts. Check your provider’s rules before adding another.</span></div>{/if}
            <label class="aaw"><span>{WS.acpName}</span><input class="field" maxlength="64" autocomplete="off" bind:value={name} /></label>
            <details class="aa-paths" open={!!form.id}>
              <summary><Icon name="folder" size={16} />Local paths <span class="sp"></span><Icon name="chevron-down" size={15} /></summary>
              <div>
            <label class="aaw"><span>{WAG.home}</span><input class="field mono" spellcheck="false" autocomplete="off" placeholder={WAG.homePh} bind:value={home} /></label>
            <p class="aacap">{WAG.homeCap(vars)}</p>
            <label class="aaw"><span>{WAG.program}</span><input class="field mono" spellcheck="false" autocomplete="off" placeholder={WAG.programPh(app.agentName(form.base))} bind:value={program} /></label>
              </div>
            </details>
          {:else}
            <div class="aa-intro"><AgentSetupArt mode="custom" /><div><strong>Agent identity</strong><p>Choose how this agent appears in conversations and menus.</p></div></div>
            {#if form.known}
              {#if knownFound(form.known) === false && form.known.command !== 'uvx'}
                <p class="aanote">{WAG.notHere} <code class="aainst">{form.known.install}</code></p>
              {:else}
                <p class="aanote">{WAG.knownNote}</p>
              {/if}
            {/if}
            <label class="aaw"><span>{WS.acpName}</span><input id="acp-name" class="field" maxlength="64" placeholder={WS.acpNamePh} autocomplete="off" bind:value={name} /></label>
            {#if app.has('project-icons')}<label class="tick aabot"><input type="checkbox" bind:checked={bot} />{WS.acpIsBot}</label>{/if}
            {#if !bot}
              <div class="acp-icon"><AcpIconPicker {icon} {busy} bind:reading onPick={url => icon = url} /></div>
            {/if}
            <h3 class="aah">Launch command</h3>
            <label class="aaw"><span>{WS.acpCommand}</span><input id="acp-cmd" class="field mono" placeholder={WS.acpCommandPh} spellcheck="false" autocomplete="off" autocapitalize="off" bind:value={command} /></label>
            <label class="aaw"><span>{WS.acpArgs}</span><input id="acp-args" class="field mono" placeholder={WS.acpArgsPh} spellcheck="false" autocomplete="off" autocapitalize="off" bind:value={args} /></label>
          {/if}
          {#if adding}
            <div class="aaenv">
              <h3 class="aah"><Icon name="terminal" size={16} />{WAE.head}</h3>
              <p class="aanote">{WAE.lead(name.trim() || app.agentName(envAgent))}</p>
              <EnvRows bind:rows={envRows} agentId={envAgent} tried={envTried} />
            </div>
          {/if}
          <div class="row">
            <button type="button" class="btn quiet k" onclick={back}>{edit || section === 'custom' ? W.cancel : WAG.back}</button>
            <span class="sp"></span>
            <button class="btn pri k" type="submit" aria-disabled={busy || reading || !name.trim() || (form.kind === 'acp' && !command.trim())}>{(form.kind === 'instance' ? form.id : form.id && !form.again) ? WS.save : WS.acpAdd}</button>
          </div>
        </form>
      {/if}
    </div>
  </SetPage>
{/if}
