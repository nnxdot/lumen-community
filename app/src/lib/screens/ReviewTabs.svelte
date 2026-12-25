<script lang="ts">
  // The review's Commits tab (what the thread's branch has that its base lacks, and the project's branch and its
  // state) and its Checks tab (the pull request, its state and its checks, with a link out).
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { Commit } from '../protocol/types';
  import { age } from '../time';
  import { gitLog, gitState, openLink, pull, refreshPr } from '../state/work.svelte';
  import { dot } from '../words';
  import { WW } from '../words-work';
  import { openGit, prInLumen } from './git/links';
  import { GL } from './git/words-open';

  let { id, tab }: { id: string; tab: 'commits' | 'checks' } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const g = $derived(s?.projectId ? app.git.get(s.projectId) : undefined);
  let commits = $state.raw<Commit[] | null>(null);
  let pulling = $state(false);
  $effect(() => {
    if (tab !== 'commits') return;
    void s?.ahead;
    void s?.updatedAt;
    void gitLog(app, id).then((c) => (commits = c));
    untrack(() => {
      if (s?.projectId && !g) void gitState(app, { projectId: s.projectId });
    });
  });
  const checkIcon = (c: string) => (c === 'passing' ? ['circle-check', 'ok'] : c === 'failing' ? ['circle-x', 'bad'] : c === 'pending' ? ['loader-circle', 'dim'] : ['circle-dashed', 'dim']);
</script>

<div class="db" style="padding-top:14px">
  <div class="in">
    {#if tab === 'commits'}
      <div class="card kv2">
        {#if s?.worktree}
          <div class="kvr"><Icon name="git-branch" size={15} /><span class="ell"><span class="mono">{WW.branchLine(s.worktree.branch, s.worktree.base, s.ahead ?? 0)}</span></span></div>
        {/if}
        {#if project && g}
          <div class="kvr">
            <Icon name="folder" size={15} />
            <span class="ell">{g.branch ? WW.projectOn(project.name, g.branch) : WW.projectDetached(project.name)}, {dot(g.upstream ? WW.aheadBehind(g.ahead, g.behind, g.upstream) : WW.noUpstream, g.dirty ? WW.dirty : WW.clean)}</span>
            {#if g.behind && app.has('git')}
              <button class="btn out k sm" aria-busy={pulling} onclick={async () => { pulling = true; const r = await pull(app, project.id); pulling = false; if (!r.ok) app.warn(r.text); }}>{WW.pull}</button>
            {/if}
          </div>
        {/if}
      </div>
      <h4 class="hd hs">{WW.commitsTab}{#if app.has('history') && s?.projectId}<span class="sp"></span><button class="lk k" onclick={() => s?.projectId && openGit(app, s.projectId, { threadId: s.worktree ? id : undefined, tab: 'history' })}>{GL.history}</button>{/if}</h4>
      {#if commits?.length}
        <div class="card">
          {#each commits as c (c.id)}
            <div class="cmr"><span class="mono sh">{c.short}</span><span class="ell bidi">{c.subject}</span><span class="tm">{dot(c.author, age(c.at, app.minute))}</span></div>
          {/each}
        </div>
      {:else if commits}
        <div class="emptybox">{WW.noCommits}</div>
      {/if}
    {:else if s?.pr}
      {@const [ic, cls] = checkIcon(s.pr.checks)}
      <div class="chk"><Icon name={s.pr.state === 'merged' ? 'git-merge' : 'git-pull-request'} size={16} /><b>{WW.prChip(s.pr.number)}</b><span>{WW.prState[s.pr.state] ?? s.pr.state}</span></div>
      <div class="chk"><Icon name={ic} size={16} class={cls} /><b>{WW.checksTab}</b><span>{WW.prChecks[s.pr.checks] ?? s.pr.checks}</span></div>
      <div class="keys" style="margin-top:14px">
        <button class="btn out k" onclick={() => s?.pr && openLink(s.pr.url)}><Icon name="external-link" size={14} />{WW.prOpenLink}</button>
        <button class="btn out k" onclick={() => refreshPr(app, id)}><Icon name="refresh-cw" size={14} />{WW.prRefresh}</button>
        {#if prInLumen(app, s?.projectId, s?.pr?.url)}<button class="btn out k" onclick={() => s?.pr && s.projectId && openGit(app, s.projectId, { tab: 'prs', item: { k: 'pr', n: s.pr.number } })}><Icon name="git-pull-request" size={14} />{GL.openPr(s.pr.number)}</button>
        <button class="btn out k" onclick={() => s?.pr && s.projectId && openGit(app, s.projectId, { tab: 'prs', item: { k: 'pr', n: s.pr.number }, watch: true })}><Icon name="eye" size={14} />{s.prWatch ? GL.watching(s.prWatch.number) : GL.watch}</button>{/if}
      </div>
    {/if}
  </div>
</div>
