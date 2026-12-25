<script lang="ts">
  // Round 26 (lane newthread, Sam's 24: "New thread should also display something when there's nothing, like maybe
  // lumens logo and some useful info"; drawing r26-notes/6-new-thread.html, approved). Above the message box, centred:
  // Lumen's mark; three tiles with what is worth knowing before she starts, each live and each a key to what it names
  // (the computer it runs on and what works there, how much the chosen agent has left with the one with most left
  // offered when it is low, the project's branch and its changed files); then "Pick up": her drafts for this place and
  // the last thread she had open. On a computer what shows is chosen by the pane's height, never by the box's (so
  // nothing comes or goes while she types): in short panes the illustration shrinks and details scroll. On a phone
  // and the Fold they stack under the mark and scroll.
  import { effects } from '../effects.svelte';
  import { visibleInterval } from '../ui/visible-interval';
  import { useApp } from '../state/context';
  import { newThreadMachine, offeredOn } from '../state/machine-agents.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import Studio from './Studio.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { leftOf, meterTone } from '../screens/settings/left';
  import { age } from '../time';
  import { W, dot } from '../words';
  import { WDR } from '../words-r25-draft';
  import { WNT } from '../words-r26-newthread';
  import { draftTitle, shownDrafts } from '../state/drafts.svelte';
  import { tileFacts } from './empty-facts';
  import './empty-r26.css';

  let { phone = false, onAgent, onOpen }: { phone?: boolean; onAgent: (id: string) => void; onOpen: (key: 'project' | 'where' | 'agent') => void } = $props();
  const app = useApp();
  const n = $derived(app.newThread);
  const machineId = $derived(newThreadMachine(app));
  const machine = $derived(machineId ? app.machine(machineId) : app.machines.find((m) => m.self));
  const agent = $derived(app.agent(n?.agentId));
  const project = $derived(app.project(n?.projectId));
  const working = $derived(machine ? [...app.shells.values()].filter((s) => s.machineId === machine.id && s.run === 'working').length : 0);
  const far = $derived(!!machine && !machine.self);
  // The computer's tile opens where it runs where there is a choice (WhereOn's), else it only says.
  const canWhere = $derived((!!app.set && app.machines.length > 1 && !project) || (app.has('worktrees') && !!project?.isGit));
  const icon = $derived(!machine || machine.self ? 'monitor' : machine.os === 'linux' ? 'server' : 'laptop');
  const facts = $derived(tileFacts(app.usage, agent, far, app.minute));
  // The agent with the most left on this computer, offered when the chosen one is low.
  const other = $derived.by(() => {
    if (!agent || facts.left === null || meterTone(facts.left) !== 'low' || far) return null;
    let best: { id: string; name: string; left: number } | null = null;
    for (const a of offeredOn(app, machineId, agent.id)) {
      if (a.id === agent.id || a.problem || a.bot) continue;
      const l = leftOf(app.usage, a.id);
      if (l !== null && l > facts.left && (!best || l > best.left)) best = { id: a.id, name: a.name, left: l };
    }
    return best;
  });
  // The project's branch and changed files, read when it is chosen and every half minute while this shows.
  let git = $state<{ id: string; branch?: string; dirty: number } | null>(null);
  $effect(() => {
    const p = project;
    if (!p?.isGit || !app.has('branches')) return;
    let gone = false;
    let reading = false;
    const read = async () => {
      if (reading || gone) return;
      reading = true;
      try {
        const r = await app.engine.call('git.branchList', { projectId: p.id, currentOnly: true });
        if (!gone) git = { id: p.id, branch: r.branches.find((b) => b.current && !b.remote)?.name, dirty: r.dirty };
      } catch {
        // The last known branch is still useful while the repository is unavailable.
      } finally {
        reading = false;
      }
    };
    void read();
    const stopRefresh = visibleInterval(read, 30_000);
    return () => {
      gone = true;
      stopRefresh();
    };
  });
  const branch = $derived(git?.id === project?.id ? (git?.branch ?? project?.branch) : project?.branch);
  const dirty = $derived(git?.id === project?.id ? git?.dirty : undefined);
  // "Pick up": her other drafts for this project (or with no project), newest first, and the thread open before.
  const drafts = $derived(shownDrafts(app, [n?.projectId ?? '']).filter((d) => d.key !== app.newKey).slice(0, phone ? 2 : 3));
  const last = $derived(app.sel ? app.shells.get(app.sel) : undefined);
  // A computer: what fits is chosen by the pane's height (the box's growth never changes it).
  let me: HTMLElement | undefined = $state();
  let room = $state(3);
  $effect(() => {
    // The detail column (New thread's own wrapper lays nothing out: `display: contents`).
    const pane = me?.closest('.ntd')?.parentElement;
    if (phone || !pane || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => {
      const h = pane.clientHeight;
      room = h >= 600 ? 3 : h >= 470 ? 2 : h >= 380 ? 1 : 0;
    });
    ro.observe(pane);
    return () => ro.disconnect();
  });
  let scene = $state('still');
  try { scene = localStorage.getItem('lumen.newScene') === 'aurora' ? 'aurora' : 'still'; } catch {}
  function toggleScene(){
    scene = scene === 'still' ? 'aurora' : 'still';
    try { localStorage.setItem('lumen.newScene',scene); } catch {}
  }
  $effect(() => {
    // The desktop scroll area ends above the composer. Its detail column spans the entire page.
    const pane = phone ? me?.parentElement : me?.closest<HTMLElement>('.det');
    if (!pane || scene !== 'aurora' || n?.text) return;
    // Keep the chosen background under reduced motion, without pointer tracking or animation.
    pane.classList.add('aurora41');
    let frame = 0;
    const point = (event: PointerEvent) => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => {
        const b = pane.getBoundingClientRect();
        pane.style.setProperty('--glow-x', (event.clientX - b.left) + 'px');
        pane.style.setProperty('--glow-y', (event.clientY - b.top) + 'px');
      });
    };
    if (effects.moves) pane.addEventListener('pointermove', point);
    return () => {
      cancelAnimationFrame(frame);
      pane.classList.remove('aurora41');
      pane.removeEventListener('pointermove', point);
      pane.style.removeProperty('--glow-x');
      pane.style.removeProperty('--glow-y');
    };
  });
</script>

{#if n}
  <div class="nte" class:phone bind:this={me} role="region" aria-label={WNT.before} data-room={phone ? 3 : room}>
    <button class="k scene41" type="button" aria-label="Interactive aurora background" aria-pressed={scene==='aurora'} onclick={toggleScene} data-tip="Toggle aurora"><Studio /></button>
    <h2>What should we work on?</h2>
    {#if drafts[0]}<button class="lk k" onclick={() => app.openDraft(drafts[0].key)}>Resume draft</button>{/if}
    <details class="more41"><summary>Project and recent work</summary>
    <div class="ntetiles">
      <svelte:element this={canWhere ? 'button' : 'div'} class={canWhere ? 'ntet k' : 'ntet still'} data-tile="where" role={canWhere ? undefined : 'group'} aria-label={canWhere ? WNT.computerTip(machine?.name ?? WNT.thisComputer) : undefined} onclick={canWhere ? () => onOpen('where') : undefined}>
        <span class="ntea"><Icon name={icon} size={15} class="ntei" /><span class="ell bidi">{machine?.name ?? WNT.thisComputer}</span><span class="ntedot" class:off={machine && !machine.online} aria-hidden="true"></span></span>
        <span class="nteb ell">{machine && !machine.online ? dot(WNT.offline, WNT.offlineLine) : dot(WNT.online, WNT.working(working))}</span>
      </svelte:element>
      <div class="ntet ntetag">
        <button class="ntetk k" data-tile="agent" aria-label={WNT.agentTip(agent?.name ?? W.agent)} onclick={() => onOpen('agent')}>
          <span class="ntea">{#if agent}<AgentPic agentId={agent.id} size={15} />{/if}<span class="ell">{agent?.name ?? W.agent}</span></span>
          <span class="nteb ell" class:low={facts.low}>{facts.line}</span>
        </button>
        {#if other}<button class="ntego k" data-tile="other" onclick={() => onAgent(other.id)}>{WNT.useOther(other.name, other.left)}</button>{/if}
      </div>
      <button class="ntet k" data-tile="project" aria-label={WNT.projectTip(project?.name ?? W.noProject)} onclick={() => onOpen('project')}>
        <span class="ntea">{#if project}<ProjectIcon {project} size={16} />{:else}<Icon name="folder" size={15} class="ntei" />{/if}<span class="ell bidi">{project?.name ?? W.noProject}</span></span>
        <span class="nteb ell">
          {#if !project}{WNT.noProjectLine}{:else if !project.isGit}{WNT.notGit}{:else}{#if branch}<span class="ntebr bidi">{branch}</span>{/if}{#if branch && dirty !== undefined}{' · '}{/if}{#if dirty !== undefined}{WNT.changed(dirty)}{/if}{/if}
        </span>
      </button>
    </div>
    {#if drafts.length || last}
      <div class="ntepk" role="group" aria-labelledby="nte-pk">
        <div class="nteg" id="nte-pk">{WNT.pickUp}</div>
        {#each drafts as d (d.key)}
          <button class="nter k" data-pick="draft" onclick={() => app.openDraft(d.key)}>
            <span class="nterd" aria-hidden="true"><Icon name="pencil" size={11} /></span>
            <span class="ntert ell"><b>{WDR.draft}</b>{' '}<span class="bidi">{draftTitle(d) || WDR.filesOnly(d.atts?.length ?? d.n.attachments?.length ?? 0)}</span></span>
            <span class="ntera">{age(d.at, app.minute)}</span>
          </button>
        {/each}
        {#if last}
          {@const lp = app.project(last.projectId)}
          <button class="nter k" data-pick="last" aria-label={`${WNT.lastThread}: ${last.title || W.untitled}`} onclick={() => app.select(last.id)}>
            {#if lp}<ProjectIcon project={lp} size={18} />{:else}<span class="nterd last" aria-hidden="true"><Icon name="message-square" size={11} /></span>{/if}
            <span class="ntert ell"><b class="bidi" class:unt={!last.title}>{last.title || W.untitled}</b>{' '}<span class="m">{dot(lp?.name, app.agentName(last.agentId))}</span></span>
            <span class="ntera">{age(last.updatedAt, app.minute)}</span>
          </button>
        {/if}
      </div>
    {/if}
    </details>
  </div>
{/if}
