<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // A pull request's page (PANELS-17, 18, 19): its state, title and branches; its conversation, files with their diffs
  // and the comments left on their lines, its checks and its commits; and the keys to comment, approve, ask for
  // changes and merge with the computer's GitHub account, to watch it from its thread, or to start a thread from it.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { age } from '../../time';
  import { dot, n0 } from '../../words';
  import { openLink } from '../../state/work.svelte';
  import type { PrPage } from '../../protocol/types-github';
  import { repoOf, type Repo } from './repo.svelte';
  import { WG } from './words-git';
  import Timeline from './Timeline.svelte';
  import GitDiff from './GitDiff.svelte';
  import PrActAsk from './PrActAsk.svelte';
  import WatchAsk from './WatchAsk.svelte';
  import { setContext } from 'svelte';
  import { ghDoc } from './gh-md';
  import GhAvatar from './GhAvatar.svelte';
  import GhLabels from './GhLabels.svelte';
  import { ghGet } from './gh-cache';
  import './ghlook.css';

  // Round 16 (ghlinks): `repo`, a page's own place (a GitHub link's pane, any repository); `at`, the tab a link named;
  // `onFail` takes what went wrong instead of the page's own words; `onGithub` false where the page's head has Open in
  // browser already.
  let { n, phone = false, repo, at, onFail, onGithub = true }: { n: number; phone?: boolean; repo?: Repo; at?: 'files' | 'commits' | 'checks'; onFail?: (e: unknown) => void; onGithub?: boolean } = $props();
  const app = useApp();
  setContext('lumen-gh', true);
  // svelte-ignore state_referenced_locally
  const r = repo ?? repoOf(app);
  let pr = $state.raw<PrPage | null>(null);
  let failed = $state<string | null>(null);
  // svelte-ignore state_referenced_locally
  let tab = $state<'talk' | 'files' | 'checks' | 'commits'>(at ?? 'talk');
  let text = $state('');
  let ask = $state<null | 'approve' | 'request-changes' | 'merge' | 'watch'>(null);
  // Round 17: what was read before shows at once (gh-cache.ts) and is read again behind it; after an action, fresh.
  let fresh = false;
  const read = () =>
    ghGet(app, 'gh.pr', { ...r.place, number: n }, fresh, (v) => (pr = v.pr)).then(
      (v) => (pr = v.pr),
      (e) => (onFail && !pr ? onFail(e) : (failed = (e as Error)?.message || String(e))),
    );
  onMount(() => {
    void read().then(() => {
      if (r.askWatch && pr?.threadId) ask = 'watch';
      r.askWatch = false;
    });
  });
  // A link read by repository name can find its local project after the PR arrives.
  const thread = $derived.by(() => {
    if (pr?.threadId) return app.shells.get(pr.threadId);
    if (!pr || !r.ghRepo || !r.projectId) return;
    for (const s of app.shells.values()) {
      if (s.projectId === r.projectId && (s.pr?.number === n || s.prWatch?.number === n)) return s;
    }
  });
  const watch = $derived(thread?.prWatch?.number === n ? thread.prWatch : undefined);
  const commits = $derived(pr?.events.filter((e) => e.kind === 'commit') ?? []);
  const talk = $derived(pr?.events.filter((e) => e.kind !== 'commit') ?? []);
  const open = $derived(pr?.state === 'open');
  const mergeWhy = $derived(!pr ? '' : pr.state === 'draft' ? WG.mergeWhy.draft : pr.state !== 'open' ? WG.mergeWhy.notOpen : pr.mergeable === 'conflicts' ? WG.mergeWhy.conflicts : '');
  const notes = (path: string) => pr?.lineComments?.filter((c) => c.path === path) ?? [];
  const icon = $derived(pr ? (pr.state === 'merged' ? 'git-merge' : pr.state === 'closed' ? 'git-pull-request-closed' : pr.state === 'draft' ? 'git-pull-request-draft' : 'git-pull-request') : '');
  // Round 17: GitHub's colours for a state: open green, merged purple, closed red, draft grey.
  const tone = (s: string) => (s === 'open' ? 'green' : s === 'merged' ? 'merged' : s === 'closed' ? 'red' : 'grey');
  async function comment() {
    const body = text.trim();
    if (!body || !pr) return;
    const ok = await r.act('comment', () => app.engine.call('gh.prAct', { ...r.place, number: n, action: 'comment', body }), ['prs'], WG.done.comment);
    if (ok) {
      text = '';
      fresh = true;
      void read();
    }
  }
  async function ready() {
    const ok = await r.act('ready', () => app.engine.call('gh.prAct', { ...r.place, number: n, action: 'ready' }), ['prs'], WG.done.ready);
    if (ok) (fresh = true), void read();
  }
  function startThread() {
    if (!pr || !r.projectId) return;
    app.view = 'item';
    app.startNew();
    app.pickProject(r.projectId);
    if (app.newThread && !app.newThread.text.trim()) app.newThread.text = WG.threadText(pr.number, pr.url);
  }
  const checkIcon = (s: string) => (s === 'passing' ? 'circle-check' : s === 'failing' ? 'circle-x' : s === 'pending' ? 'loader-circle' : 'circle-dashed');
</script>

{#if pr}
  <div class="gpage">
    <h2 class="gtitle bidi">{pr.title} <span class="gnum">#{pr.number}</span></h2>
    <p class="gmeta">
      <span class="stl {tone(pr.state)}"><Icon name={icon} size={11} />{WG.prState[pr.state]}</span><GhAvatar login={pr.author} size={18} />
      <span class="ell"><span class="mono">{WG.into(pr.head, pr.base)}</span> · {dot(WG.by(pr.author), age(pr.createdAt, app.minute))}</span>
    </p>
    {#if pr.tags?.length}<p class="grefs big"><GhLabels tags={pr.tags} /></p>{/if}
    <div class="gstat">
      <span class="gck ck-{pr.checks}"><Icon name={checkIcon(pr.checks)} size={15} />{WG.checks[pr.checks]}</span>
      {#if pr.review !== 'none'}<span class="stl {pr.review === 'approved' ? 'green' : pr.review === 'changes' ? 'amber' : 'grey'}">{WG.review[pr.review]}</span>{/if}
      {#if open}<span class="gmg" class:bad={pr.mergeable === 'conflicts'}><Icon name={pr.mergeable === 'conflicts' ? 'circle-alert' : 'git-merge'} size={14} />{WG.mergeable[pr.mergeable]}</span>{/if}
      {#if watch}<span class="stl grey"><Icon name="eye" size={11} />{WG.watching(n)}</span>{/if}
    </div>
    {#if onGithub || (thread && (open || pr.state === 'draft')) || (!thread && r.projectId) || (pr.state === 'draft' && pr.mine)}<div class="gkeys">
      {#if onGithub}<button class="btn out k" onclick={() => openLink(pr!.url)}><Icon name="external-link" size={15} />{WG.openOnGithub}</button>{/if}
      {#if thread && (open || pr.state === 'draft')}<button class="btn out k" onclick={() => (ask = 'watch')}><Icon name="eye" size={15} />{watch ? WG.watching(n) : WG.watch}…</button>{/if}
      {#if !thread && r.projectId}<button class="btn out k" onclick={startThread}><Icon name="square-pen" size={15} />{WG.startThread}</button>{/if}
      {#if pr.state === 'draft' && pr.mine}<button class="btn out k" aria-busy={r.doing === 'ready'} onclick={ready}>{WG.ready}</button>{/if}
    </div>{/if}
    <div class="seg3 gptab" role="tablist" aria-label={pr.title}>
      {#each [['talk', WG.prTabs.talk, talk.length], ['files', WG.prTabs.files, pr.files.length], ['checks', WG.prTabs.checks, pr.checkRuns.length], ['commits', WG.prTabs.commits, commits.length]] as const as [id, label, c] (id)}
        <button class="k" class:on={tab === id} role="tab" aria-selected={tab === id} onclick={() => (tab = id)}>{label}{#if c}<span class="c num">{n0(c)}</span>{/if}</button>
      {/each}
    </div>
    {#if tab === 'talk'}
      <div class="gtb gbodymd">{#if pr.body}<Markdown text={ghDoc(pr.body, pr.repo)} repo={pr.repo} />{:else}<p class="gempty sm">{WG.noBody}</p>{/if}</div>
      <Timeline events={talk} repo={pr.repo} />
      <div class="gbox">
        <textarea class="field" rows="3" bind:value={text} placeholder={WG.commentPlaceholder} aria-label={WG.commentPlaceholder}></textarea>
        <div class="gkeys end">
          {#if open || pr.state === 'draft'}
            <button class="btn out k" aria-disabled={pr.mine} data-tip={pr.mine ? WG.cannotOwn : undefined} onclick={() => !pr?.mine && (ask = 'request-changes')}>{WG.requestChanges}…</button>
            <button class="btn out k" aria-disabled={pr.mine} data-tip={pr.mine ? WG.cannotOwn : undefined} onclick={() => !pr?.mine && (ask = 'approve')}><Icon name="check" size={15} />{WG.approve}…</button>
          {/if}
          <span class="sp"></span>
          <button class="btn out k" aria-disabled={!text.trim()} aria-busy={r.doing === 'comment'} onclick={comment}><Icon name="message-square" size={15} />{WG.commentKey}</button>
          {#if open || pr.state === 'draft'}<button class="btn pri k" aria-disabled={!!mergeWhy} data-tip={mergeWhy || undefined} onclick={() => !mergeWhy && (ask = 'merge')}><Icon name="git-merge" size={15} />{WG.mergeKey}…</button>{/if}
        </div>
      </div>
    {:else if tab === 'files'}
      <div class="gdiffs">
        {#each pr.files as f (f.path)}
          <GitDiff path={f.path} add={f.add} del={f.del} notes={notes(f.path)} read={() => app.engine.call('gh.prFile', { ...r.place, number: n, path: f.path })} />
          {#each notes(f.path).filter((c) => c.line === undefined) as c, i (i)}<div class="gnote2"><b>{c.author}</b><span class="bidi">{c.body}</span></div>{/each}
        {/each}
      </div>
    {:else if tab === 'checks'}
      <div class="glist gchecks">
        {#each pr.checkRuns as c, i (i)}
          <div class="glr">
            <span class="gck ck-{c.state === 'skipped' ? 'none' : c.state}"><Icon name={c.state === 'skipped' ? 'circle-dashed' : checkIcon(c.state)} size={15} /></span>
            <span class="ell gcn"><b>{c.name}</b>{#if c.workflow}<span class="tm">{' · '}{c.workflow}</span>{/if}</span>
            <span class="tm gcs">{WG.checkState[c.state]}</span>
            {#if c.url}<button class="ib sm k" aria-label={WG.openOnGithub} data-tip={WG.openOnGithub} onclick={() => openLink(c.url!)}><Icon name="external-link" size={14} /></button>{:else}<span class="glsp" aria-hidden="true"></span>{/if}
          </div>
        {:else}
          <p class="gempty sm">{WG.noChecks}</p>
        {/each}
      </div>
    {:else}
      <Timeline events={commits} repo={pr.repo} />
    {/if}
  </div>
  {#if ask === 'watch' && thread}
    <WatchAsk threadId={thread.id} number={n} onDone={() => (ask = null)} />
  {:else if ask && ask !== 'watch'}
    <PrActAsk {pr} what={ask} onDone={() => (ask = null)} onActed={read} repo={r} />
  {/if}
{:else if failed}
  <p class="gempty">{failed}</p>
{:else}
  <GitSkeleton label={WG.loading} detail />
{/if}
