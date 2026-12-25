<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // Round 16, lane ghlinks: what a GitHub link names, as Lumen's own page: a pull request, an issue (or the pull
  // request an issue's number turns out to be), a commit of one of this computer's projects, else the repository. For
  // any repository: one of this computer's projects' is read through its project (so its threads, Watch and Start a
  // thread are there), any other by its name (`GitPlace.repo`). Signed out, gh missing, or a repository GitHub doesn't
  // show to this account: the page says so, with Sign in and Open in browser.
  import { onMount, tick, untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { openLink } from '../../state/link';
  import type { GhAt } from './gh-ref';
  import { Repo } from './repo.svelte';
  import { projectForLink, readRemotes } from './links';
  import { WGL } from './words-ghlinks';
  import PrPage from './PrPage.svelte';
  import IssuePage from './IssuePage.svelte';
  import CommitPage from './CommitPage.svelte';
  import RepoPage from './RepoPage.svelte';
  import SignInCard from './SignInCard.svelte';
  import GhList from './GhList.svelte';
  import { ghWarm } from './gh-cache';

  let { at, threadId, touch = false, onProject, onKind }: { at: GhAt; threadId?: string; touch?: boolean; onProject?: (pid: string | null) => void; onKind?: (k: GhAt['k']) => void } = $props();
  const app = useApp();
  const r = new Repo(app);
  // svelte-ignore state_referenced_locally
  let kind = $state<GhAt['k']>(at.k);
  let ready = $state(false);
  // Round 17: the pane's tabs follow what the page turned out to be (an issue's number that is a pull request).
  $effect(() => onKind?.(kind));
  let problem = $state.raw<{ k: 'signed-out' | 'missing' | 'other'; text: string } | null>(null);
  let tries = $state(0);
  const machineId = $derived(threadId ? app.shells.get(threadId)?.machineId : undefined);
  const where = $derived(app.machine(machineId)?.name ?? app.machineName);

  onMount(() => {
    let live = true;
    const pid = projectForLink(app, at.repo);
    onProject?.(pid);
    if (pid) r.projectId = pid;
    else r.ghRepo = at.repo;
    // Only a commit needs a local checkout before it can be read. Start all other
    // pages by name and let local checkout / thread actions appear as we find them.
    ready = !!pid || at.k !== 'commit';
    if (at.k === 'issue' && at.n) ghWarm(app, 'gh.pr', { ...r.place, number: at.n });
    if (!pid) {
      void tick().then(() => readRemotes(app)).then(() => {
        if (!live) return;
        const found = projectForLink(app, at.repo);
        if (found) {
          r.projectId = found;
          if (at.k === 'commit') r.ghRepo = null;
          onProject?.(found);
        }
        ready = true;
      });
    }
    const off = app.engine.listen((f) => {
      if (f.event === 'github' && f.data.status.signIn?.state === 'signed-in' && problem) again();
    });
    return () => {
      live = false;
      off();
    };
  });

  function again() {
    problem = null;
    kind = at.k;
    tries++;
  }
  const unavailable = (e: unknown) => (e as { code?: string })?.code === 'unavailable';
  function fail(e: unknown) {
    const text = (e as Error)?.message || String(e);
    problem = { k: unavailable(e) ? (/not signed in/.test(text) ? 'signed-out' : /not installed/.test(text) ? 'missing' : 'other') : 'other', text };
  }
  // An issue's number may be a pull request's: gh says so either by its address or by refusing it as an issue.
  const issueRead = (x: { url: string }) => {
    if (!/\/pull\/\d+/.test(x.url)) return true;
    untrack(() => (kind = 'pr'));
    return false;
  };
  const issueFail = (e: unknown) => (unavailable(e) ? fail(e) : (kind = 'pr'));
  // A commit this computer's project doesn't have yet.
  let commitGone = $state(false);
  const away = $derived(
    kind === 'commit' && (!r.projectId || commitGone) ? (r.projectId ? WGL.commitMissing(at.sha!) : WGL.commitAway(at.sha!)) : kind === 'blob' ? WGL.fileAway(at.path!, at.ref!) : kind === 'tree' ? (at.path ? WGL.fileAway(at.path, at.ref!) : WGL.treeAway(at.ref!)) : '',
  );
</script>

<div class="ghbody" class:touch>
  {#if problem}
    <div class="gpage ghprob">
      {#if problem.k === 'signed-out'}
        <!-- The card says it isn't signed in there, and signs in. -->
        <SignInCard {machineId} {where} {touch} out />
      {:else}
        <Icon name="circle-alert" size={18} />
        <p class="ghsay">{problem.k === 'missing' ? WGL.missing(where) : WGL.cantSee(where)}</p>
        {#if problem.k === 'other'}<details class="ghdet"><summary class="k">{WGL.inDetail}</summary><p class="mono">{problem.text}</p></details>{/if}
      {/if}
      <div class="gkeys">
        <button class="btn pri k" onclick={() => openLink(at.href)}><Icon name="external-link" size={15} />{WGL.openInBrowser}</button>
        {#if problem.k === 'other'}<button class="btn out k" onclick={() => app.openSettings('account')}><Icon name="log-in" size={15} />{WGL.signIn}…</button>{/if}
        <button class="btn out k" onclick={again}><Icon name="refresh-cw" size={15} />{WGL.tryAgain}</button>
      </div>
    </div>
  {:else if !ready}
    <GitSkeleton label={WGL.reading} detail={kind === 'pr' || kind === 'issue' || kind === 'commit'} />
  {:else}
    {#key `${kind}:${tries}`}
      {#if kind === 'pr'}
        <PrPage n={at.n!} repo={r} at={at.tab} phone={touch} onFail={fail} onGithub={false} />
      {:else if kind === 'issue'}
        <IssuePage n={at.n!} repo={r} phone={touch} onRead={issueRead} onFail={issueFail} onGithub={false} />
      {:else if kind === 'prs' || kind === 'issues'}
        <GhList repo={r} prs={kind === 'prs'} name={at.repo} onFail={fail} />
      {:else if kind === 'commit' && r.projectId && !commitGone}
        <CommitPage id={at.sha!} repo={r} phone={touch} onFail={() => (commitGone = true)} />
      {:else}
        {#if away}<p class="ghaway">{away}</p>{/if}
        <RepoPage repo={r} lists={false} phone={touch} onFail={fail} />
      {/if}
    {/key}
  {/if}
</div>
