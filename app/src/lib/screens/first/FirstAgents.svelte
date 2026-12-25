<script lang="ts">
  // The first open's one guide (polish10-computer p8): three steps in order, each with what it needs and ticked when
  // it is done. 1 Add a project; 2 Sign in an agent: the agents found here, ready, not signed in (with the command
  // that signs it in and Check again) or not found; 3 Start a thread, or try the Demo agent. On a computer it is the
  // detail; on a Fold the right page; on a phone the list. The keys are left to the list's foot and Settings → Keys.
  import { useApp } from '../../state/context';
  import AgentPic from '../../ui/AgentPic.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Mark from '../../ui/Mark.svelte';
  import Prompt from '../Prompt.svelte';
  import { W } from '../../words';
  import AgentState from '../settings/AgentState.svelte';
  import { WF } from '../../words-first';
  import { openProjects } from '../../projects/open.svelte';
  import { WPJ } from '../../projects/words-projects';
  import { WR } from '../../words-reach';
  import { shell } from '../../shell';
  import { tryDemo } from './try-demo';
  import AgentMissing from '../settings/AgentMissing.svelte';
  import { forgetMissingPlans } from '../../state/agent-missing.svelte';

  /** intro: Lumen's mark, the title and its line above the steps (the detail, a Fold's right page). */
  let { intro = false }: { intro?: boolean } = $props();
  const app = useApp();
  const agents = $derived(app.agents.filter((a) => a.id !== 'fake' && !a.bot));
  const demo = $derived(app.agent('fake'));
  const anyFound = $derived(agents.some((a) => a.installed));
  const hasProject = $derived(app.projects.length > 0);
  const hasAgent = $derived(agents.some((a) => a.installed && !a.problem));
  const hasThread = $derived(app.all.length > 0);
  const signIn = $derived(agents.some((a) => a.installed && a.problem === 'not-signed-in' && a.signIn));
  const where = $derived(app.client ? app.machineName : '');
  let checking = $state(false);
  let asking = $state(false);
  async function again() {
    checking = true;
    forgetMissingPlans(app);
    try {
      await app.engine.agentsRefresh();
    } catch (e) {
      app.fail(e);
    } finally {
      checking = false;
    }
  }
  async function add() {
    if (!shell.on) return void (asking = true);
    try {
      const folder = await shell.pickFolder(W.addProjectTitle);
      if (folder) await app.addProject(folder);
    } catch (e) {
      app.fail(e);
    }
  }
</script>

{#if intro}
  <Mark size={40} class="fmark" />
  <h2 class="tt">{WF.setUpTitle}</h2>
  {#if demo?.installed && !hasThread && !hasProject}
    <button class="btn out k" onclick={() => tryDemo(app)}>{WF.tryDemo}</button>
    <p class="gt">{WR.demoNote}</p>
  {/if}
  <p class="qq">{WF.startText}</p>
{/if}
<ol class="guide" aria-label={WF.setUpTitle}>
  <li class:done={hasProject} aria-current={!hasProject ? 'step' : undefined}>
    <span class="n" aria-hidden="true">{#if hasProject}<Icon name="check" size={13} />{:else}1{/if}</span>
    <div class="w">
      <b>{WR.step1}{#if hasProject}<span class="sr"> · {WR.stepDone}</span>{/if}</b>
      <span class="gt">{app.client ? (app.has('project-new') ? WPJ.firstPhone(where) : WR.step1Phone(where)) : WR.step1Text}</span>
      {#if !hasProject && (!app.client || app.has('project-new'))}<span class="gk"><button class="btn pri k" onclick={() => (app.has('project-new') && (shell.on || app.client) ? openProjects({ kind: 'new' }) : add())}><Icon name="folder-plus" size={15} />{W.addProject}</button></span>{/if}
    </div>
  </li>
  <li class:done={hasAgent} aria-current={hasProject && !hasAgent ? 'step' : undefined}>
    <span class="n" aria-hidden="true">{#if hasAgent}<Icon name="check" size={13} />{:else}2{/if}</span>
    <div class="w">
      <b>{WR.step2}{#if hasAgent}<span class="sr"> · {WR.stepDone}</span>{/if}</b>
      <span class="gt">{anyFound ? (app.client ? WR.step2Phone(where) : WR.step2Text) : WR.step2None}{#if !signIn}{' '}<button class="lk k" aria-disabled={checking} onclick={again}>{WF.checkAgain}</button>{/if}</span>
      {#if agents.length}
        <div class="card agents">
          {#each agents as a (a.id)}
            <div class="fl ag" class:off={!a.installed}>
              <AgentPic agentId={a.id} size={18} face="fl" />
              <b class="ell bidi">{a.name}</b>
              {#if a.installed && a.version}<span class="vs num">{a.version}</span>{/if}
              <span class="sp"></span>
              <AgentState agent={a} />
            </div>
            {#if !a.installed && a.problem !== 'not-here'}<AgentMissing agent={a} compact />{/if}
            {#if a.installed && a.problem === 'not-signed-in' && a.signIn}
              <div class="cmd">
                <span class="cm wrap">{a.signIn}</span>
                <span class="sp"></span>
                <span class="thn"><span class="then">{WR.runThen}</span> <button class="lk k" aria-disabled={checking} onclick={again}>{WF.checkAgain}</button></span>
                <button class="ib sm k" aria-label={W.copyCommand} data-tip={W.copyCommand} onclick={() => app.copy(a.signIn!)}><Icon name="copy" size={14} /></button>
              </div>
            {/if}
          {/each}
        </div>
      {/if}
    </div>
  </li>
  <li class:done={hasThread} aria-current={hasProject && hasAgent && !hasThread ? 'step' : undefined}>
    <span class="n" aria-hidden="true">{#if hasThread}<Icon name="check" size={13} />{:else}3{/if}</span>
    <div class="w">
      <b>{WR.step3}{#if hasThread}<span class="sr"> · {WR.stepDone}</span>{/if}</b>
      <span class="gt">{WR.step3Text}</span>
      {#if !hasThread}
        <span class="gk">
          <button class="btn out k" onclick={() => app.startNew()}><Icon name="square-pen" size={15} />{W.newThread}</button>
          {#if demo?.installed && hasProject}
            <span class="or">{WR.or}</span>
            <button class="btn out k" onclick={() => tryDemo(app)}>{WF.tryDemo}</button>
            <span class="dn">{WR.demoNote}</span>
          {/if}
        </span>
      {/if}
    </div>
  </li>
</ol>
{#if app.has('import') && !app.all.length}{#await import('../../import/FirstImport.svelte') then m}<m.default />{/await}{/if}

{#if asking}
  <Prompt title={W.addProjectTitle} action={W.add} mono placeholder="/Users/you/Developer/project" onDone={(v) => { asking = false; if (v?.trim()) void app.addProject(v.trim()); }} />
{/if}
