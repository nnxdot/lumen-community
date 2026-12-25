<script lang="ts">
  import { draftFast, fastModel, setDraftFast } from '../screens/compose/fast';
  import FastBadge from '../screens/compose/FastBadge.svelte';
  // New thread on a phone and a Fold. Round 14 (Sam's 27, drawing r14-major/p-pnew.png): three pickers in place of
  // the rows of chips that ran off the screen: the project, the agent with how much of its limit is left, and where it
  // runs (when the project is a git repository). Each shows what is chosen and opens its list (Bits UI's menu: the
  // arrows move, Enter chooses, Esc closes); the sheet is shorter for it. Everything the chips offered is in the lists:
  // No project, every agent and bot (one that needs a sign-in opens it, as before), the folder or a worktree.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import { agentsOn, fitNewThread, newThreadMachine } from '../state/machine-agents.svelte';
  import Icon from '../ui/Icon.svelte';
  import Face from '../ui/Face.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import LeftWord from '../screens/LeftWord.svelte';
  import ModelMenu from '../screens/compose/ModelMenu.svelte';
  import { effortLevels, keptEffort } from '../screens/compose/effort-key';
  import { modelWords } from '../model-name';
  import { providerOf } from '../models-r12';
  import { manyProviders } from '../newthread/model-groups';
  import { WC, effortName } from '../words-compose';
  import { byKey } from '../ui/input';
  import { W } from '../words';
  import { WW } from '../words-work';
  import { WN } from '../words-newthread';
  import { W14 } from './words-r14';
  import { canMakeProject, newProjectFromNew } from '../newthread/new-project';
  import '../newthread/newthread.css';

  let { onAgent }: { onAgent: (id: string) => void } = $props();
  // Round 26 (Sam's 5: "closing that modal should be manual, do this for all spots where a model picker is"): the
  // agent's picker is the one picker of the agent, its model and its effort (ModelMenu, a sheet here), which stays up
  // while she chooses until she drags or taps it away.
  const app = useApp();
  const n = $derived(app.newThread);
  // Round 22 (Sam): only the agents the chosen computer has; nothing offers to install (ModelMenu's `offeredOn`).
  // A project on a computer without the chosen agent moves New thread to one it has.
  $effect(() => fitNewThread(app));
  const project = $derived(app.project(n?.projectId));
  const agent = $derived(agentsOn(app, newThreadMachine(app))?.find(a => a.id === n?.agentId) ?? app.agent(n?.agentId));
  const git = $derived(app.has('worktrees') && !!project?.isGit);
  const face = $derived(app.face(n?.agentId));
  const activeFast = $derived(n && draftFast(n, newThreadMachine(app)));
  const hasFast = $derived(activeFast && fastModel(agent, n?.model)?.id === activeFast);
  const model = $derived(n ? app.modelName(n.agentId, n.model, agent) : undefined);
  // Round 26 (Sam's 44): the chosen model's provider where the agent's come from several (its key's name).
  const prov = $derived.by(() => {
    const m = agent?.models.find((x) => x.id === (n?.model ?? agent?.defaultModel));
    return m && agent && manyProviders(agent.models) ? providerOf(m) : '';
  });
  const effortWord = $derived(n?.effort && effortLevels(agent, n.model).includes(n.effort) ? effortName(n.effort) : undefined);
  function pickModel(m: string) {
    const cur = app.newThread;
    if (!cur) return;
    const k = keptEffort(cur.effort, effortLevels(agent, cur.model), effortLevels(agent, m));
    app.newThread = { ...cur, model: m, ...(k !== undefined ? { effort: k || undefined } : {}) };
  }
  const pickEffort = (ef: string) => app.newThread && (app.newThread = { ...app.newThread, effort: ef || undefined });
  const cls = () => (byKey() ? 'pop still np14' : 'pop np14');
  // The keyboard's room, read from the visual viewport (where the web view does not shrink for it): the sheet stands
  // on it, on a phone and on a Fold's page alike (as NewLines did). Written only when it moves.
  let me = $state<HTMLElement | null>(null);
  $effect(() => {
    const sheet = me?.closest<HTMLElement>('.sheet');
    const vv = window.visualViewport;
    if (!sheet || !vv) return;
    const on = () => {
      const kb = Math.max(0, Math.round(window.innerHeight - vv.height - vv.offsetTop));
      sheet.style.setProperty('--ntkb', `${kb}px`);
      sheet.classList.toggle('kbup', kb > 0);
    };
    on();
    vv.addEventListener('resize', on);
    return () => vv.removeEventListener('resize', on);
  });
</script>

{#if n}
  <div class="ntl np14w" bind:this={me}>
    <!-- Round 22 (Sam): New project… last, also with no project yet (where this engine can make one). -->
    {#if app.projects.length || canMakeProject(app)}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger class="np14 k" data-np="project" aria-label={W14.pickerOf(W.project, project?.name ?? W.noProject)}>
          {#if project}<ProjectIcon {project} size={18} /><span class="ell bidi">{project.name}</span>{:else}<Icon name="folder" size={16} class="npi" /><span class="ell">{W.noProject}</span>{/if}<Icon name="chevron-down" size={14} class="npc" />
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content class={cls()} side="bottom" align="start" sideOffset={6} collisionPadding={12} loop>
            <DropdownMenu.RadioGroup value={n.projectId ?? ''} onValueChange={(v) => app.pickProject(v || undefined)}>
              {#each app.projects as p (p.id)}
                <DropdownMenu.RadioItem class="pi" value={p.id} closeOnSelect>
                  {#snippet children({ checked })}<ProjectIcon project={p} size={18} /><span class="ell bidi">{p.name}</span><span class="sp"></span>{#if checked}<Icon name="check" size={15} class="tick" />{/if}{/snippet}
                </DropdownMenu.RadioItem>
              {/each}
              <DropdownMenu.RadioItem class="pi" value="" closeOnSelect>
                {#snippet children({ checked })}<Icon name="folder" size={16} /><span class="ell">{W.noProject}</span><span class="sp"></span>{#if checked}<Icon name="check" size={15} class="tick" />{/if}{/snippet}
              </DropdownMenu.RadioItem>
            </DropdownMenu.RadioGroup>
            {#if canMakeProject(app)}
              <DropdownMenu.Separator class="sepr" />
              <DropdownMenu.Item class="pi ntnewp" onSelect={() => newProjectFromNew(app)}><Icon name="folder-plus" size={16} /><span class="ell">{WN.newProject}</span></DropdownMenu.Item>
            {/if}
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
    {/if}
    <ModelMenu fastModels={activeFast ? [activeFast] : []} onFast={(id,on) => setDraftFast(app,id,on)} agents agentId={n.agentId} machineId={newThreadMachine(app)} model={n.model} effort={n.effort} label={W14.pickerOf(W.agent, [agent?.name ?? '', modelWords(model ?? WC.agentDefault, effortWord), prov].filter(Boolean).join(' · '))} cls="np14 k npag" onAgent={onAgent} onWhy={onAgent} onModel={pickModel} onEffort={pickEffort}>
      {#snippet button()}{#if agent?.bot}<Face size="mini" mark={face.mark} colour={face.colour} />{:else if agent}{#if hasFast}<span style="position:relative;display:inline-flex;flex:none"><AgentIcon agentId={agent.id} size={16} /><FastBadge /></span>{:else}<AgentIcon agentId={agent.id} size={16} />{/if}{/if}<span class="ell">{agent?.name ?? W.agent}</span>{#if agent?.bot}<BotLabel />{/if}{#if agent && agent.installed && !agent.problem}<LeftWord agentId={agent.id} machineId={newThreadMachine(app)} />{/if}<Icon name="chevron-down" size={14} class="npc" />{/snippet}
    </ModelMenu>
    {#if git}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger class="np14 k" data-np="where" aria-label={W14.pickerOf(WN.runsIn, n.worktree ? WW.worktree : WW.folder)}>
          <Icon name={n.worktree ? 'git-branch' : 'folder'} size={16} class="npi" /><span class="ell">{n.worktree ? W14.worktreeShort : W14.folderShort}</span><Icon name="chevron-down" size={14} class="npc" />
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content class={cls()} side="bottom" align="start" sideOffset={6} collisionPadding={12} loop>
            <DropdownMenu.RadioGroup value={n.worktree ? 'wt' : 'folder'} onValueChange={(v) => (app.newThread = { ...n, worktree: v === 'wt' })}>
              <DropdownMenu.RadioItem class="pi" value="folder" closeOnSelect>
                {#snippet children({ checked })}<Icon name="folder" size={16} /><span class="ell">{WW.folder}</span><span class="sp"></span>{#if checked}<Icon name="check" size={15} class="tick" />{/if}{/snippet}
              </DropdownMenu.RadioItem>
              <DropdownMenu.RadioItem class="pi" value="wt" closeOnSelect>
                {#snippet children({ checked })}<Icon name="git-branch" size={16} /><span class="ell">{WW.worktree}</span><span class="sp"></span>{#if checked}<Icon name="check" size={15} class="tick" />{/if}{/snippet}
              </DropdownMenu.RadioItem>
            </DropdownMenu.RadioGroup>
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
    {/if}
  </div>
{/if}
