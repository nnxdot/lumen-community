<script lang="ts">
  import { checkouts, keyOf, localPicker } from './thread/repositories';
  import { fields } from './thread/fields.svelte';
  // Round 2 in a thread's top bar, loaded when first needed: where the thread works (the project's folder, or its own
  // worktree and branch) and its pull request with its checks, as chips; and the dialogs its More menu opens (round
  // 11: the menu's items are bar/MoreItems.svelte).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import GitAsk from './GitAsk.svelte';
  import Ask from './Ask.svelte';
  import { openLink, undoTo, work } from '../state/work.svelte';
  import { WW } from '../words-work';
  import ThreadMemory from './memory/ThreadMemory.svelte';
  import { openGit, prInLumen } from './git/links';
  import { gitState } from '../state/work.svelte';
  import { GL } from './git/words-open';

  let { id, part }: { id: string; part: 'chips' | 'dialogs' } = $props();
  const app = useApp();
  const wk = work(app);
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  let repositories = $state(false);
  const choices = $derived(part === 'chips' && s && localPicker({
    desktop: app.layout === 'computer', client: app.client, guest: !!app.guest,
    bot: app.isBot(s.agentId), enabled: app.has('multi-repo'), online: app.status === 'open',
  }) ? checkouts(s, app.projects, app.info?.machineId) : []);
  /** /undo: the newest of the person's messages that has a checkpoint. */
  function lastWithCheckpoint() {
    const es = app.detail?.id === id ? app.detail.entries : [];
    for (let i = es.length - 1; i >= 0; i--) {
      const e = es[i];
      if (e.type === 'user' && e.checkpoint) return e.id;
    }
    return undefined;
  }
  // Its project's remote, once, so the pull request's chip knows whether its page is Lumen's (GITHUB.md).
  $effect(() => {
    const pid = s?.pr && s.projectId;
    if (pid && app.has('github') && !app.git.get(pid)) void gitState(app, { projectId: pid });
  });
  const cut = (b: string) => (b.length > 28 ? [b.slice(0, b.length - 12), b.slice(-12)] : [b, '']);
</script>

{#if part === 'chips' && s}
  {#if choices.length > 1}
    <button class="chipst k" aria-haspopup="dialog" data-tip="Link repositories, review and commit" onclick={() => repositories = true}><Icon name="git-branch" size={13} />Repositories</button>
    {#if repositories}
      {#key JSON.stringify([id, keyOf(choices[0]), s.agentId, s.model])}
        {#await import('./thread/Repositories.svelte') then M}
          <M.default {s} {choices} close={() => repositories = false} />
        {/await}
      {/key}
    {/if}
  {/if}
  {#if fields.branch && app.has('worktrees') && s.worktree}
    {@const [a, b] = cut(s.worktree.branch)}
    <!-- GITHUB.md: the branch opens the thread's checkout in the Repository place. -->
    <button class="chipst wt k" data-tip="{WW.inWorktree(s.worktree.branch)}. {WW.worktreeTip(s.worktree.path, s.worktree.base)}" onclick={() => s?.projectId && app.has('branches') && openGit(app, s.projectId, { threadId: id, tab: 'branches' })}><Icon name="git-branch" size={13} /><span class="mid"><span class="ma">{a}</span><span class="mb">{b}</span></span></button>
  {/if}
  <!-- A thread in the project's own folder has no chip: the crumb beside it already names the project, and its title
       needs the room (a Windows or Linux bar at 1,200 px cut both). -->
  {#if fields.pr && app.has('pull-requests') && s.pr}
    <!-- GITHUB.md (PANELS-22): its page in Lumen where the engine has it, else GitHub's; an eye while it is watched. -->
    {@const inLumen = prInLumen(app, s.projectId, s.pr.url)}
    <button class="chipst pr k" class:ok={s.pr.checks === 'passing'} class:bad={s.pr.checks === 'failing'} data-tip="{WW.prState[s.pr.state] ?? s.pr.state} · {WW.prChecks[s.pr.checks] ?? ''}{s.prWatch ? ` · ${GL.watching(s.prWatch.number)}` : ''} · {inLumen ? GL.openPr(s.pr.number) : WW.prOpenLink}" onclick={() => s?.pr && (inLumen && s.projectId ? openGit(app, s.projectId, { tab: 'prs', item: { k: 'pr', n: s.pr.number } }) : openLink(s.pr.url))}>
      <Icon name={s.prWatch ? 'eye' : s.pr.state === 'merged' ? 'git-merge' : 'git-pull-request'} size={13} />{WW.prChip(s.pr.number)}<span class="pcs">{WW.prChecks[s.pr.checks] ?? ''}</span>
    </button>
  {/if}
{:else if part === 'dialogs' && wk.ask?.id === id}
  {#if wk.ask.what === 'memory'}
    <ThreadMemory {id} onDone={() => (wk.ask = null)} />
  {:else if wk.ask.what === 'undo'}
    {@const last = lastWithCheckpoint()}
    <Ask title={WW.undoAsk} text={WW.undoText(app.agentName(s?.agentId))} yes={WW.undoKey} onYes={() => { wk.ask = null; if (last) void undoTo(app, id, last); else app.warn(WW.nothingToUndo); }} onDone={() => (wk.ask = null)} />
  {:else}
    <GitAsk {id} what={wk.ask.what} onDone={() => (wk.ask = null)} />
  {/if}
{/if}
