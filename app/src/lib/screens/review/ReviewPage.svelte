<script lang="ts">
  import GitSkeleton from "../git/GitSkeleton.svelte";
  // Round 28 (lane review, Sam's 111; drawing r28-notes/30b-review.html, "goes in as drawn"): Review as a page about
  // her repositories, built from the GitHub pages' own parts (GhView's bar, the underlined tabs, the list as one card).
  // The head: Review's mark, then a small mark per repository with its default branch's health (health only: the
  // sidebar's repositories are the filter). Tabs Needs you · Pull requests · Issues · Security with their counts. A
  // row opens in place; a pull request's whole page is one key away, in the same place, Back to return. Signed out:
  // one line and one key, as the GitHub pages say it. `touch`: a phone's and the Fold's, under the list's own title.
  import { onMount } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import Menu from '../../ui/Menu.svelte';
  import type { BoardRepo } from '../../protocol/types-review';
  import { useApp } from '../../state/context';
  import '../../ui/icons-more';
  import Icon from '../../ui/Icon.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import Count from '../../ui/Count.svelte';
  import { n0 } from '../../words';
  import { age } from '../../time';
  import { openLink } from '../../state/link';
  import { dragRegion } from '../../shell/window.svelte';
  import { WRV } from '../../words-r28-review';
  import { WGL } from '../git/words-ghlinks';
  import type { GhAt } from '../git/gh-ref';
  import GhAvatar from '../git/GhAvatar.svelte';
  import GhBody from '../git/GhBody.svelte';
  import SignInCard from '../git/SignInCard.svelte';
  import { inTauri } from '../../engine/in-tauri';
  import { allowed } from './connectors/model';
  import Connectors from './connectors/Connectors.svelte';
  import GhPager from '../git/GhPager.svelte';
  import ReviewRow from './ReviewRow.svelte';
  import { agentOfThread, boardLists, chooseRepo, loadBoard, PAGE, pages, rv, sideCounts, sources, watchBoard } from './board.svelte';
  import { attention, attentionPage } from './attention';
  import { lists, type Row, type Tab } from './rows';
  import '../git/ghlook.css';
  import '../git/git.css';
  import '../git/ghview.css';
  import './review.css';

  let { touch = false }: { touch?: boolean } = $props();
  const app = useApp();
  let pageElement: HTMLElement | undefined;
  onMount(() => {
    // Touch layouts reuse the Inbox scroller. Start a fresh board at its
    // first section even if the previous list was scrolled deep into the rows.
    if (touch && !rv.open && !pages.offset && !pages.extra) {
      const list = pageElement?.closest<HTMLElement>('.plist, .flist');
      if (list) list.scrollTop = 0;
    }
    const off = watchBoard(app);
    return () => {
      rv.connectors = false;
      off();
    };
  });
  const canConnect = $derived(allowed(inTauri(), touch, app));

  const L = $derived(boardLists(app));
  $effect(() => {
    app.reviewNeeds = rv.problem ? null : rv.repo ? sideCounts(app).all : L.needs.length;
  });
  const TABS: [Tab, string, string][] = [
    ['needs', WRV.tabs.needs, 'inbox'],
    ['prs', WRV.tabs.prs, 'git-pull-request'],
    ['issues', WRV.tabs.issues, 'circle-dot'],
    ['security', WRV.tabs.security, 'shield-alert'],
  ];
  const count = (t: Tab) => (t === 'needs' ? L.needs.length : L[t].length);
  const overview = $derived(L[rv.tab]);
  const offset = $derived(Math.min(pages.offset, Math.max(0, Math.ceil(overview.length / PAGE) - 1) * PAGE));
  const groups = $derived(attention(L.needs));
  const sections = $derived(attentionPage(groups, offset, PAGE));
  const rows = $derived(pages.extra
    ? lists(pages.extra, [], rv.repo, agentOfThread(app), (id) => app.agentName(id))[rv.tab]
    : overview.slice(offset, offset + PAGE));
  const more = $derived((!pages.extra && offset + PAGE < overview.length) || !!pages.queue().length);
  let quiet = $state(0);
  const quietPage = $derived(Math.min(quiet, Math.max(0, Math.ceil(L.quiet.length / PAGE) - 1)));
  $effect(() => {
    rv.repo;
    rv.board?.at;
    quiet = 0;
  });
  const repos = $derived(rv.board?.repos ?? []);
  const gaps = $derived.by(() => {
    const g = (rv.board?.gaps ?? []).filter((x) => x.why === 'scope' && (!rv.repo || x.repo.toLowerCase() === rv.repo.toLowerCase()));
    if (!g.length) return '';
    const kinds = [...new Set(g.map((x) => WRV.gapKind[x.kind]))].join(', ');
    const names = [...new Set(g.map((x) => x.repo.split('/').pop()))].join(', ');
    return WRV.gapScope(kinds, names);
  });
  const failed = $derived((rv.board?.repos ?? []).filter((r) => r.error && (!rv.repo || r.repo.toLowerCase() === rv.repo.toLowerCase())));
  const where = $derived(app.machineName || app.machines.find((m) => m.self)?.name || '');

  function pick(t: Tab) {
    pages.reset();
    quiet = 0;
    rv.tab = t;
    rv.open = null;
    rv.start = null;
  }
  // Arrow keys move along the tabs, as a tab list does.
  function tabKey(e: KeyboardEvent) {
    const i = TABS.findIndex(([t]) => t === rv.tab);
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d && e.key !== 'Home' && e.key !== 'End') return;
    e.preventDefault();
    e.stopPropagation();
    const index = e.key === 'Home' ? 0 : e.key === 'End' ? TABS.length - 1 : (i + d + TABS.length) % TABS.length;
    const next = TABS[index][0];
    pick(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-tab="${next}"]`)?.focus();
  }
  // A pull request's whole page: in place on a computer (Back returns); a page of its own on a phone and the Fold.
  async function toPage(r: Row) {
    const pr = r.pr;
    if (!pr) return;
    const at: GhAt = { repo: pr.repo, k: 'pr', n: pr.number, href: pr.url };
    if (touch || app.layout !== 'computer') {
      const { openGh } = await import('../git/gh-links.svelte');
      return openGh(app, at);
    }
    rv.page = at;
  }
  function copy() {
    if (!rv.page) return;
    app.copy(rv.page.href);
    app.say(WGL.copied);
  }
  // Esc on the pull request's page: back to Review.
  function keydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || !rv.page || (e.target as HTMLElement | null)?.matches('textarea, input')) return;
    e.preventDefault();
    rv.page = null;
  }
</script>

<svelte:window onkeydown={keydown} />

{#snippet repoIcon(repo?: BoardRepo)}
  {@const project = repo?.projectId ? app.project(repo.projectId) : undefined}
  {#if project}
    <ProjectIcon {project} size={18} />
  {:else if repo}
    <GhAvatar login={repo.repo.split('/')[0]} size={18} square />
  {:else}
    <Icon name="layout-grid" size={16} />
  {/if}
{/snippet}

{#snippet marks()}
  {#if repos.length > 1 || (repos.length === 1 && repos[0].health !== 'unknown')}
    <span class="rvmarks" role="list" aria-label={WRV.repos}>
      {#each repos as r (r.repo)}
        {@const name = r.repo.split('/').pop() ?? r.repo}
        <span class="rvmark" role="listitem" aria-label={r.health === 'unknown' ? WRV.health.unknown(name) : WRV.health[r.health](name, r.branch)} data-tip={r.health === 'unknown' ? WRV.health.unknown(name) : WRV.health[r.health](name, r.branch)}>
          {@render repoIcon(r)}
          {#if r.health === 'passing' || r.health === 'failing'}<span class="rvbd" class:no={r.health === 'failing'}><Icon name={r.health === 'passing' ? 'check' : 'x'} size={8} /></span>{:else if r.health === 'pending'}<span class="rvbd wait"></span>{/if}
        </span>
      {/each}
    </span>
  {/if}
{/snippet}

{#snippet list(items: Row[], quiet = false, first = true)}
  <ul class="ghrows rvrows" class:quiet>
    {#each items as r, i (r.key)}
      <ReviewRow {r} top={first && !quiet && i === 0} {touch} onPage={toPage} />
    {/each}
  </ul>
{/snippet}

<section class="ghv rvpage" bind:this={pageElement} class:touch aria-label={WRV.review}>
  {#if canConnect && rv.connectors}
    <Connectors back={() => (rv.connectors = false)} />
  {:else if rv.page && !touch}
    <div class="ghbar" data-tauri-drag-region={dragRegion}>
      <button class="ib k" aria-label={WGL.back} data-tip={WGL.back} onclick={() => (rv.page = null)}><Icon name="arrow-left" /></button>
      <b class="ghtitle ghname"><span class="ell bidi">{rv.page.repo}</span><span class="ghsuf">#{rv.page.n}</span></b>
      <span class="sp"></span>
      <button class="ib k" aria-label={WGL.copyLink} data-tip={WGL.copyLink} onclick={copy}><Icon name="link" /></button>
      <button class="btn out k ghopen" aria-label={WGL.openInBrowser} onclick={() => openLink(rv.page!.href)}><Icon name="external-link" size={14} /><span>{WGL.openInBrowser}</span></button>
    </div>
    <div class="ghscroll" data-cx="gh:">
      {#key rv.page.href}<GhBody at={rv.page} />{/key}
    </div>
  {:else}
    {#if !touch}
      <div class="ghbar" data-tauri-drag-region={dragRegion}>
        <span class="rvhic" aria-hidden="true"><Icon name="git-pull-request" size={18} /></span>
        <b class="ghtitle">{WRV.review}</b>
        <span class="sp"></span>
        {@render marks()}
        {#if canConnect}
          <button class="btn out k ghopen" aria-label="Connectors" data-tip="Connectors" onclick={() => (rv.connectors = true)}>
            <Icon name="link" size={14} /><span>Connectors</span>
          </button>
        {/if}
      </div>
    {/if}
    {#if !rv.problem}
      <!-- svelte-ignore a11y_interactive_supports_focus -->
      <div class="ghtabs rvtabs" class:touch role="tablist" tabindex="-1" aria-label={WRV.lists} onkeydown={tabKey}>
        {#each TABS as [t, words, ic] (t)}
          <button class="ghtab k" role="tab" data-tab={t} aria-label={words + (rv.board || t === 'needs' ? ' · ' + count(t) + (sources(t).length ? '+' : '') : '')} aria-selected={rv.tab === t} aria-current={rv.tab === t ? 'page' : undefined} tabindex={rv.tab === t ? 0 : -1} onclick={() => pick(t)}>
            {#if !touch}<Icon name={ic} size={14} />{/if}<span class="rv-long">{words}</span>{#if touch}<span class="rv-short">{{ needs: 'Needs you', prs: 'PRs', issues: 'Issues', security: 'Security' }[t]}</span>{/if}{#if rv.board || t === 'needs'}<span class="rvc"><Count text={n0(count(t)) + (sources(t).length ? '+' : '')} /></span>{/if}
          </button>
        {/each}
      </div>
    {/if}
    <div class="ghscroll rvscroll" class:pdet={touch} data-cx="gh:">
      {#if rv.problem === 'signed-out'}
        <div class="ghprob rvprob">
          <SignInCard {where} {touch} out />
        </div>
        <!-- Threads ready to look at are Lumen's own: they still need her with GitHub signed out. -->
        {#if L.needs.length}{@render list(L.needs)}{/if}
      {:else if rv.problem}
        <div class="ghprob rvprob">
          <Icon name="circle-alert" size={18} />
          <p class="ghsay">{rv.problem === 'missing' ? WRV.missing : WRV.failed}</p>
          {#if rv.problem === 'other' && rv.said}<details class="ghdet"><summary class="k">{WGL.inDetail}</summary><p class="mono">{rv.said}</p></details>{/if}
          <div class="gkeys"><button class="btn out k" onclick={() => loadBoard(app, true)}><Icon name="refresh-cw" size={15} />{WRV.tryAgain}</button></div>
        </div>
      {:else}
        {#if touch && (repos.length > 1 || rv.repo)}
          <Menu cls="rv-filter k" label={WRV.repos + ': ' + (rv.repo ?? WRV.allRepos)} align="start" popCls="rv-repos">
            {#snippet button()}
              {@render repoIcon(repos.find(r => r.repo === rv.repo))}
              <span class="ell bidi">{rv.repo ?? WRV.allRepos}</span>
              <Icon name="chevron-down" size={15} />
            {/snippet}
            <DropdownMenu.RadioGroup value={rv.repo ?? ''} onValueChange={v => chooseRepo(app, v || null)} aria-label={WRV.repos}>
              {#each [undefined, ...repos] as repo (repo?.repo ?? '')}
                <DropdownMenu.RadioItem class="pi" value={repo?.repo ?? ''} closeOnSelect>
                  {#snippet children({ checked })}
                    {@render repoIcon(repo)}
                    <span class="bidi">{repo?.repo ?? WRV.allRepos}</span>
                    {#if checked}<Icon name="check" size={15} class="tick" />{/if}
                  {/snippet}
                </DropdownMenu.RadioItem>
                {#if !repo}<DropdownMenu.Separator class="sepr" />{/if}
              {/each}
            </DropdownMenu.RadioGroup>
          </Menu>
        {/if}
        {#if !rv.board && rv.tab !== 'needs'}
          <GitSkeleton label={WRV.reading} />
        {:else if rv.tab === 'needs' && sections.length}
          {#each sections as section, i (section.title)}
            <h2 class="rv-section"><Icon name={section.icon} size={15} />{section.title} <span>{n0(section.total)}</span></h2>
            {@render list(section.rows, false, i === 0)}
          {/each}
        {:else if rows.length}
          {@render list(rows)}
        {:else if rv.board && !repos.length && !L.needs.length}
          <div class="gempty rvempty rvline"><Icon name="circle-alert" size={16} />{WRV.noRepos}</div>
        {:else if !rv.board && rv.loading}
          <GitSkeleton label={WRV.reading} />
        {:else}
          <div class="gempty rvempty rvline rvok"><Icon name="circle-check" size={16} />{rv.tab === 'needs' ? WRV.nothing : WRV.nothingHere[rv.tab]}</div>
        {/if}
        <GhPager page={1 + offset / PAGE + pages.history.length} {more} busy={pages.busy}
          move={(forward) => pages.move(app, forward, overview.length)} first=".rvrows .rvt" />
        {#if rv.tab === 'needs' && L.quiet.length}
          <div class="rvmo" class:open={rv.more}>
            <button class="rvmore k" aria-expanded={rv.more} onclick={() => (rv.more = !rv.more)}><Icon name="chevron-right" size={12} /><span><b>{WRV.more(L.quiet.length)}</b> · {WRV.moreWhy}</span></button>
            {#if rv.more}
              {@render list(L.quiet.slice(quietPage * PAGE, (quietPage + 1) * PAGE), true)}
              <GhPager page={quietPage + 1} more={(quietPage + 1) * PAGE < L.quiet.length} first=".quiet .rvt"
                move={async (forward) => { quiet = quietPage + (forward ? 1 : -1); rv.open = rv.start = null; return true; }} />
            {/if}
          </div>
        {/if}
        {#if rv.tab === 'security' && gaps}<p class="rvnote">{gaps}</p>{/if}
        {#each failed as f (f.repo)}<p class="rvnote">{WRV.repoFailed(f.repo)}</p>{/each}
        {#if rv.board}
          <p class="rvread">
            <span>{WRV.read(age(rv.board.at, app.minute))}</span>
            <button class="rvagain k" aria-busy={rv.loading} onclick={() => loadBoard(app, true)}><Icon name="refresh-cw" size={12} />{WRV.refresh}</button>
          </p>
        {/if}
      {/if}
    </div>
  {/if}
</section>
