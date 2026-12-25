<script lang="ts">
  // New thread on a phone and a Fold (round 9, polish10-phone p2): project, agent and where it runs, one named line
  // each; a line with more than fits slides sideways, as the tab pills do. The chips are today's, placed again (Lumi
  // stays in the agent line, at its end). The line that is chosen keeps its chosen chip in view.
  import { useApp } from '../state/context';
  import { fitNewThread, newThreadMachine, offeredOn } from '../state/machine-agents.svelte';
  import Icon from '../ui/Icon.svelte';
  import Face from '../ui/Face.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import LeftWord from '../screens/LeftWord.svelte';
  import { W } from '../words';
  import { WW } from '../words-work';
  import { WN } from '../words-newthread';
  import './newthread.css';

  let { onAgent }: { onAgent: (id: string) => void } = $props();
  const app = useApp();
  const n = $derived(app.newThread);
  // Round 22 (Sam): only the agents the chosen computer has; nothing offers to install.
  const here = $derived(offeredOn(app, newThreadMachine(app), n?.agentId));
  const agents = $derived([...here.filter((a) => !a.bot), ...here.filter((a) => a.bot)]);
  // A project on a computer without the chosen agent moves New thread to one it has.
  $effect(() => fitNewThread(app));
  const git = $derived(app.has('worktrees') && !!app.project(n?.projectId)?.isGit);
  // The keyboard's room, read here from the visual viewport (where the web view does not shrink for it): the sheet
  // stands on it, on a phone and on a Fold's page alike, whatever the root measures. Written only when it moves.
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
  /** The chosen chip in view when the sheet opens (its line scrolled, never the page). r14 (item 4): only when it
   *  starts out of view, so a long chosen name never scrolls No project, the line's first chip, away. */
  function inView(el: HTMLElement) {
    const on = el.querySelector<HTMLElement>('.chip.on');
    if (on && on.offsetLeft > el.clientWidth - 48) el.scrollLeft = on.offsetLeft - 16;
  }
</script>

{#if n}
  <div class="ntl" bind:this={me}>
    {#if app.projects.length}
      <div class="ntlr">
        <span class="ntll" id="ntl-p">{W.project}</span>
        <div class="ntls chips" role="radiogroup" aria-labelledby="ntl-p" use:inView>
          <!-- r14 (item 4): No project first, never at the end of a line of 40 projects. -->
          <button class="chip k" class:on={!n.projectId} role="radio" aria-checked={!n.projectId} onclick={() => app.pickProject(undefined)}><Icon name="folder" size={13} />{W.noProject}</button>
          {#each app.projects as p (p.id)}
            <button class="chip k" class:on={n.projectId === p.id} role="radio" aria-checked={n.projectId === p.id} onclick={() => app.pickProject(p.id)}><ProjectIcon project={p} size={16} /><span class="ell bidi">{p.name}</span></button>
          {/each}
        </div>
      </div>
    {/if}
    <div class="ntlr">
      <span class="ntll" id="ntl-a">{W.agent}</span>
      <div class="ntls chips" role="radiogroup" aria-labelledby="ntl-a" use:inView>
        {#each agents as a (a.id)}
          {@const f = app.face(a.id)}
          <button class="chip k" class:on={n.agentId === a.id} role="radio" aria-checked={n.agentId === a.id} aria-disabled={!!a.problem} onclick={() => onAgent(a.id)}>{#if a.bot}<Face size="mini" mark={f.mark} colour={f.colour} />{a.name}<BotLabel />{:else}<AgentIcon agentId={a.id} size={15} />{a.name}{/if}{#if a.installed && !a.problem}<LeftWord agentId={a.id} machineId={newThreadMachine(app)} />{/if}</button>
        {/each}
      </div>
    </div>
    {#if git}
      <div class="ntlr">
        <span class="ntll" id="ntl-w">{WN.runsIn}</span>
        <div class="ntls chips" role="radiogroup" aria-labelledby="ntl-w">
          <button class="chip k" class:on={!n.worktree} role="radio" aria-checked={!n.worktree} onclick={() => (app.newThread = { ...n, worktree: false })}><Icon name="folder" size={13} />{WW.folder}</button>
          <button class="chip k" class:on={!!n.worktree} role="radio" aria-checked={!!n.worktree} onclick={() => (app.newThread = { ...n, worktree: true })}><Icon name="git-branch" size={13} />{WW.worktree}</button>
        </div>
      </div>
    {/if}
  </div>
{/if}
