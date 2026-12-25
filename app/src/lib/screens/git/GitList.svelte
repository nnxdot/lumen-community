<script lang="ts">
  import GhPager from './GhPager.svelte';
  import GitSkeleton from "./GitSkeleton.svelte";
  // The Repository place's lists: its head (Back, the project, Read again, the tab's own key), its four tabs, a stopped
  // merge's banner, and the tab's rows. Branches holds the stashes too, as the current Lumen's Repository sheet does.
  // A computer's middle column, a Fold's left page, a phone's page.
  import { untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import { dragRegion } from '../../shell/window.svelte';
  import Icon from '../../ui/Icon.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import { age } from '../../time';
  import { W, dot, n0 } from '../../words';
  import { repoOf, type GitItem } from './repo.svelte';
  import { GIT_TABS, WG, type GitTab } from './words-git';
  import { layout } from './graph';
  import GraphCell from './GraphCell.svelte';
  import GhProblem from './GhProblem.svelte';
  import BranchAsk from './BranchAsk.svelte';
  import StashAsk from './StashAsk.svelte';
  import PlaceBar from '../../places/PlaceBar.svelte';

  let { phone = false, fold = false, showSideKey = false }: { phone?: boolean; fold?: boolean; showSideKey?: boolean } = $props();
  const app = useApp();
  const r = repoOf(app);
  const touch = $derived(phone || fold);
  const project = $derived(r.project);
  const tabs = $derived(GIT_TABS.filter((t) => t !== 'stashes' && (t === 'branches' ? app.has('branches') : t === 'history' ? app.has('history') : app.has('github'))));
  const g = $derived(r.projectId ? app.git.get(r.projectId) : undefined);
  const local = $derived(r.branches?.branches.filter((b) => !b.remote) ?? []);
  const remote = $derived(r.branches?.branches.filter((b) => b.remote) ?? []);
  const rows = $derived(r.history ? layout(r.history, r.history.find((c) => c.refs?.some((x) => x.startsWith('HEAD')))?.id ?? r.history[0]?.id) : []);
  const lanes = $derived(rows.reduce((n, row) => Math.max(n, row.width), 1));
  const openPrs = $derived(r.prPages.page === 1 ? r.prs?.length : undefined);
  let ask = $state<null | 'branch' | 'stash'>(null);
  $effect(() => {
    // Stashes load with the branches.
    if (r.tab === 'branches' && r.projectId && !r.stashes && app.has('stashes')) untrack(() => void r.load('stashes'));
  });
  const isOn = (it: GitItem) => JSON.stringify(r.item) === JSON.stringify(it);
  function pick(it: GitItem) {
    r.item = it;
  }
  function close() {
    app.view = 'item';
  }
  function refresh() {
    void r.load(r.tab, true);
    if (r.tab === 'branches') void r.load('stashes', true);
    void r.readConflicts();
  }
  const where = $derived(app.machine(project?.machineId)?.name ?? app.machineName);
  const prSince = (at: number) => age(at, app.minute);
  const refName = (x: string) => x.replace(/^HEAD -> /, '').replace(/^tag: /, '');
</script>

{#snippet keys()}
  <button class="ib k" aria-label={WG.refresh} data-tip={WG.refresh} aria-busy={!!r.loading[r.tab]} onclick={refresh}><Icon name="refresh-cw" /></button>
  {#if r.tab === 'branches' && app.has('branches')}
    <button class="ib k" aria-label={WG.newBranch} data-tip={WG.newBranch} onclick={() => (ask = 'branch')}><Icon name="plus" /></button>
  {/if}
{/snippet}

{#if touch}
  <div class="pnav">
    <div class="rowx">
      <button class="rb k" aria-label={WG.back} onclick={close}><Icon name="chevron-left" size={19} /></button>
      <span class="ttl"><h1 class="ell">{WG.place}</h1><small class="ell">{project?.name}{#if g?.branch}{' · '}{g.branch}{/if}</small></span>
      <button class="rb k" aria-label={WG.refresh} aria-busy={!!r.loading[r.tab]} onclick={refresh}><Icon name="refresh-cw" size={19} /></button>
    </div>
    <div class="ptabs gptabs" role="tablist" aria-label={WG.place}>
      {#each tabs as t (t)}
        <button class="k" class:on={r.tab === t} role="tab" aria-selected={r.tab === t} onclick={() => r.pick(t)}>{WG.tabs[t]}</button>
      {/each}
    </div>
  </div>
{:else}
  <!-- Round 10: the places' title row over the Repository's own. -->
  <PlaceBar />
  <div class="lh glh" data-tauri-drag-region={dragRegion}>
    <button class="ib k" aria-label={WG.close} data-tip={WG.close} onclick={close}><Icon name="arrow-left" /></button>
    {#if project}<ProjectIcon {project} size={18} />{/if}
    <h1 class="lhh"><span class="gpn bidi">{project?.name}</span>{#if g?.branch}<span class="gbr mono">{g.branch}</span>{/if}</h1>
    {@render keys()}
  </div>
  <div class="tabs gtabs" role="tablist" aria-label={WG.place}>
    {#each tabs as t (t)}
      <button class="k" class:on={r.tab === t} role="tab" aria-selected={r.tab === t} onclick={() => r.pick(t)}>{WG.tabs[t]}{#if t === 'prs' && openPrs && r.prState === 'open'}<span class="c num">{n0(openPrs)}{r.prPages.reply?.next ? '+' : ''}</span>{/if}</button>
    {/each}
  </div>
{/if}

<div class="gl" class:plist={touch} aria-label={WG.tabs[r.tab]}>
  {#if r.conflicts?.op}
    <button class="gbanner k" class:on={isOn({ k: 'conflicts' })} onclick={() => pick({ k: 'conflicts' })}>
      <Icon name="git-merge" size={16} />
      <span class="gbt"><b>{WG.stopped[r.conflicts.op]}</b><span class="ell">{dot(WG.bringing(r.conflicts.theirs, r.conflicts.ours), WG.conflictFiles(r.conflicts.files.length))}</span></span>
      <span class="gbk">{WG.bannerKey}</span>
    </button>
  {/if}
  {#if r.tab === 'branches'}
    {#if r.problem.branches}
      <p class="gempty">{r.problem.branches.text}</p>
    {:else if r.branches}
      {#if touch}
        <div class="gphk">
          <button class="btn out k" onclick={() => (ask = 'branch')}><Icon name="plus" size={15} />{WG.newBranch}</button>
          {#if app.has('stashes')}<button class="btn out k" aria-disabled={!g?.dirty} data-tip={g?.dirty ? undefined : WG.nothingToStash} onclick={() => g?.dirty && (ask = 'stash')}><Icon name="layers" size={15} />{WG.stash}</button>{/if}
        </div>
      {/if}
      {#if r.branches.worktree}<p class="gnote">{WG.worktreeStays}</p>{/if}
      {#if !local.length && !remote.length}<p class="gempty">{WG.noBranches}</p>{/if}
      {#each local as b (b.name)}
        {@render branchRow(b)}
      {/each}
      {#if remote.length}
        <button class="gh ghk k" aria-expanded={r.showRemote} onclick={() => (r.showRemote = !r.showRemote)}><Icon name={r.showRemote ? 'chevron-down' : 'chevron-right'} size={13} />{r.showRemote ? WG.hideRemote : WG.showRemote(remote.length)}</button>
        {#if r.showRemote}{#each remote as b (b.name)}{@render branchRow(b)}{/each}{/if}
      {/if}
      {#if app.has('stashes')}
        <div class="gh gsh"><span>{WG.tabs.stashes}</span><span class="sp"></span>{#if !touch}<button class="lk k" aria-disabled={!g?.dirty} data-tip={g?.dirty ? undefined : WG.nothingToStash} onclick={() => g?.dirty && (ask = 'stash')}>{WG.stash}…</button>{/if}</div>
        {#each r.stashes ?? [] as s (s.id)}
          <button class="grow k" class:on={isOn({ k: 'stash', id: s.id })} onclick={() => pick({ k: 'stash', id: s.id })}>
            <span class="gic"><Icon name="layers" size={16} /></span>
            <span class="gt ell bidi">{s.message}</span>
            <span class="gs ell">{dot(s.branch ? WG.onBranch(s.branch) : undefined, age(s.at, app.minute), s.files.length ? WG.files(s.files.length) : undefined)}</span>
          </button>
        {:else}
          {#if r.stashes}<p class="gempty sm">{WG.noStashes}</p>{/if}
        {/each}
      {/if}
    {:else}
      <GitSkeleton label={WG.loading} />
    {/if}
  {:else if r.tab === 'history'}
    <div class="gseg">
      <div class="seg3" role="group" aria-label={WG.tabs.history}>
        <button class="k" class:on={r.historyAll} aria-pressed={r.historyAll} onclick={() => r.setHistoryAll(true)}>{WG.all}</button>
        <button class="k" class:on={!r.historyAll} aria-pressed={!r.historyAll} onclick={() => r.setHistoryAll(false)}>{WG.headOnly}</button>
      </div>
    </div>
    {#if r.problem.history}
      <p class="gempty">{r.problem.history.text}</p>
    {:else if r.history}
      {#each r.history as c, i (c.id)}
        <button class="grow hrow k" class:on={isOn({ k: 'commit', id: c.id })} onclick={() => pick({ k: 'commit', id: c.id })} style:--lanes={lanes}>
          <GraphCell row={rows[i]} {lanes} h={touch ? 64 : 52} />
          <span class="gt ell bidi">{c.subject}</span>
          <span class="gs">{#if c.refs?.length}<span class="grefs">{#each c.refs.slice(0, 2) as x (x)}<span class="gref" class:head={x.startsWith('HEAD')} class:tag={x.startsWith('tag:')}>{#if x.startsWith('tag:')}<Icon name="tag" size={11} />{/if}{refName(x)}</span>{/each}{#if c.refs.length > 2}<span class="gref">+{c.refs.length - 2}</span>{/if}</span>{/if}<span class="gmetat"><span class="mono">{c.short}</span> · {c.author} · {age(c.at, app.minute)}</span></span>
        </button>
      {:else}
        <p class="gempty">{WG.noCommits}</p>
      {/each}
      {#if r.historyMore}<button class="lk k gmore" onclick={() => r.more()}>{WG.more}</button>{/if}
    {:else}
      <GitSkeleton label={WG.loading} />
    {/if}
  {:else if r.tab === 'prs'}
    <div class="gseg">
      <div class="seg3" role="group" aria-label={WG.tabs.prs}>
        {#each [['open', WG.prsOpen], ['merged', WG.prsMerged], ['closed', WG.prsClosed]] as [s, l] (s)}
          <button class="k" class:on={r.prState === s} aria-pressed={r.prState === s} onclick={() => ((r.prState = s as typeof r.prState), r.load('prs', true))}>{l}</button>
        {/each}
      </div>
    </div>
    {#if r.problem.prs}
      <GhProblem p={r.problem.prs} {where} {touch} />
    {:else if r.prs}
      {#each r.prs as x (x.number)}
        <button class="grow k" class:on={isOn({ k: 'pr', n: x.number })} onclick={() => pick({ k: 'pr', n: x.number })}>
          <span class="gic pr-{x.state}"><Icon name={x.state === 'merged' ? 'git-merge' : x.state === 'closed' ? 'git-pull-request-closed' : x.state === 'draft' ? 'git-pull-request-draft' : 'git-pull-request'} size={16} /></span>
          <span class="gt ell bidi">{x.title || W.untitled}</span>
          <span class="gs ell">{#if x.state === 'draft'}<span class="stl grey">{WG.prState.draft}</span>{:else if x.review === 'changes'}<span class="stl amber">{WG.review.changes}</span>{:else if x.review === 'approved' && x.state === 'open'}<span class="stl green">{WG.review.approved}</span>{/if}#{x.number} · {x.author} · {prSince(x.at)}</span>
          <span class="gx">
            {#if x.checks !== 'none'}<span class="gck ck-{x.checks}" data-tip={WG.checks[x.checks]} aria-label={WG.checks[x.checks]}><Icon name={x.checks === 'passing' ? 'circle-check' : x.checks === 'failing' ? 'circle-x' : 'loader-circle'} size={15} /></span>{/if}
            {#if x.comments}<span class="gcm num"><Icon name="message-square" size={13} />{n0(x.comments)}</span>{/if}
            {#if x.threadId}<span class="gck" data-tip={WG.threadOn}><Icon name="message-square-text" size={14} /></span>{/if}
          </span>
        </button>
      {:else}
        <p class="gempty">{WG.noPrs[r.prState]}</p>
      {/each}
      <GhPager page={r.prPages.page} more={!!r.prPages.reply?.next} busy={r.prPages.busy} move={(forward) => r.prPages.move(forward)} first=".grow" />
    {:else}
      <GitSkeleton label={WG.loading} />
    {/if}
  {:else if r.tab === 'issues'}
    <div class="gseg">
      <div class="seg3" role="group" aria-label={WG.tabs.issues}>
        {#each [['open', WG.issuesOpen], ['closed', WG.issuesClosed]] as [s, l] (s)}
          <button class="k" class:on={r.issueState === s} aria-pressed={r.issueState === s} onclick={() => ((r.issueState = s as typeof r.issueState), r.load('issues', true))}>{l}</button>
        {/each}
      </div>
    </div>
    {#if r.problem.issues}
      <GhProblem p={r.problem.issues} {where} {touch} />
    {:else if r.issues}
      {#each r.issues as x (x.number)}
        <button class="grow k" class:on={isOn({ k: 'issue', n: x.number })} onclick={() => pick({ k: 'issue', n: x.number })}>
          <span class="gic" class:iss-open={x.open}><Icon name="circle-dot" size={16} /></span>
          <span class="gt ell bidi">{x.title}</span>
          <span class="gs ell">#{x.number} · {x.author} · {age(x.at, app.minute)}{#if x.labels?.length}{' · '}{x.labels.join(', ')}{/if}</span>
          {#if x.comments}<span class="gx"><span class="gcm num"><Icon name="message-square" size={13} />{n0(x.comments)}</span></span>{/if}
        </button>
      {:else}
        <p class="gempty">{WG.noIssues[r.issueState] ?? WG.noIssues.all}</p>
      {/each}
      <GhPager page={r.issuePages.page} more={!!r.issuePages.reply?.next} busy={r.issuePages.busy} move={(forward) => r.issuePages.move(forward)} first=".grow" />
    {:else}
      <GitSkeleton label={WG.loading} />
    {/if}
  {/if}
</div>

{#snippet branchRow(b: NonNullable<typeof r.branches>['branches'][number])}
  <button class="grow k" class:on={isOn({ k: 'branch', name: b.name })} class:cur={b.current} onclick={() => pick({ k: 'branch', name: b.name })}>
    <span class="gic" class:cur={b.current}><Icon name={b.current ? 'check' : 'git-branch'} size={16} /></span>
    <span class="gt ell"><span class="mono">{b.name}</span></span>
    <span class="gs ell">{#if b.current}<span class="stl grey">{WG.current}</span>{/if}{#if b.threadId}<span class="stl grey">{WG.threadOn}</span>{/if}<span class="bidi">{b.subject}</span> · {age(b.at, app.minute)}</span>
    {#if !b.remote && (b.ahead || b.behind || b.gone)}
      <span class="gx gab num" data-tip={b.gone ? WG.gone : [b.ahead ? WG.ahead(b.ahead) : '', b.behind ? WG.behind(b.behind) : '', b.against ? WG.against(b.against) : ''].filter(Boolean).join(', ')}>
        {#if b.gone}<Icon name="circle-alert" size={14} />{:else}{#if b.ahead}<span>↑{WG.short(b.ahead)}</span>{/if}{#if b.behind}<span>↓{WG.short(b.behind)}</span>{/if}{/if}
      </span>
    {/if}
  </button>
{/snippet}

{#if ask === 'branch'}<BranchAsk onDone={() => (ask = null)} />{/if}
{#if ask === 'stash'}<StashAsk dirty={r.branches?.dirty ?? 0} onDone={() => (ask = null)} />{/if}
