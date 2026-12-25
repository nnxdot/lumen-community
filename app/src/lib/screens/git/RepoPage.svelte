<script lang="ts">
  // The repository's own page (PANELS-21): its name, whether it is private, what it says it is, its figures, its
  // default branch, and its README. Here, where the place opens; what this computer's checkout is on comes first.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { age } from '../../time';
  import { dot, n0 } from '../../words';
  import { openLink, gitState } from '../../state/work.svelte';
  import type { RepoPage } from '../../protocol/types-github';
  import { repoOf, type Repo, type GhProblem as Problem } from './repo.svelte';
  import { WG } from './words-git';
  import GhProblem from './GhProblem.svelte';
  import { setContext } from 'svelte';
  import { ghDoc, slug } from './gh-md';
  import GhAvatar from './GhAvatar.svelte';
  import GhLabels from './GhLabels.svelte';
  import { ghGet } from './gh-cache';
  import { pieces } from './gh-pieces';
  import './ghlook.css';

  // Round 16 (ghlinks): `repo`, a page's own place (a GitHub link's pane, any repository), where the lists are not beside
  // it (`lists` false: no keys to them); `onFail` takes what went wrong instead of the page's own words.
  let { phone = false, repo, lists = true, onFail }: { phone?: boolean; repo?: Repo; lists?: boolean; onFail?: (e: unknown) => void } = $props();
  const app = useApp();
  setContext('lumen-gh', true);
  // svelte-ignore state_referenced_locally
  const r = repo ?? repoOf(app);
  const g = $derived(r.projectId ? app.git.get(r.projectId) : undefined);
  let page = $state.raw<RepoPage | null>(null);
  let problem = $state.raw<Problem | null>(null);
  const where = $derived(app.machine(r.project?.machineId)?.name ?? app.machineName);
  // Round 17: a README's link to one of its own headings (`#installation`) goes there in the page.
  function toHeading(e: MouseEvent) {
    const a = (e.target as Element | null)?.closest?.('a');
    const href = a?.getAttribute('href') ?? '';
    const at = page && href.toLowerCase().startsWith(`https://github.com/${page.repo.toLowerCase()}#`) ? decodeURIComponent(href.slice(href.indexOf('#') + 1)) : '';
    if (!at) return;
    e.preventDefault();
    e.stopPropagation();
    const h = [...(e.currentTarget as HTMLElement).querySelectorAll('h3')].find((x) => slug(x.textContent ?? '') === at.toLowerCase());
    h?.scrollIntoView({ block: 'start', behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
  }
  // Round 18: the README a piece at a time: the first at once, one more each turn of the page until all are drawn.
  const parts = $derived(page?.readme ? pieces(ghDoc(page.readme, page.repo, page.defaultBranch)) : []);
  let upto = $state(1);
  $effect(() => {
    if (upto >= parts.length) return;
    const t = setTimeout(() => upto++, 0);
    return () => clearTimeout(t);
  });
  onMount(() => {
    if (r.projectId && !g) void gitState(app, { projectId: r.projectId });
    if (!app.has('github')) return;
    const show = (x: { repo: RepoPage }) => {
      page = x.repo;
      r.repoName = x.repo.repo;
    };
    void ghGet(app, 'gh.repo', r.place, false, show).then(
      show,
      (e) => {
        if (onFail) return onFail(e);
        const text = (e as Error)?.message || String(e);
        const code = (e as { code?: string })?.code;
        problem = { k: code === 'unavailable' ? (/signed in/.test(text) ? 'signed-out' : /installed/.test(text) ? 'missing' : /GitHub/.test(text) ? 'not-github' : 'other') : 'other', text };
      },
    );
  });
</script>

<div class="gpage">
  <h2 class="gtitle bidi ghrepo-t">{#if page}<GhAvatar login={page.repo.split('/')[0]} size={28} square />{/if}<span>{page?.repo ?? r.project?.name}</span></h2>
  <p class="gmeta">
    {#if page}<span class="stl grey"><Icon name={page.private ? 'lock' : 'globe'} size={11} />{page.private ? WG.repoPrivate : WG.repoPublic}</span>{/if}
    <span class="ell">{dot(g?.branch ? `${g.branch}${g.upstream ? ` → ${g.upstream}` : ''}` : undefined, page?.defaultBranch ? WG.defaultBranch(page.defaultBranch) : undefined, page?.language, page?.pushedAt ? WG.pushed2(age(page.pushedAt, app.minute)) : undefined)}</span>
  </p>
  {#if page?.description}<p class="gdesc bidi">{page.description}</p>{/if}
  {#if page}
    <dl class="gfig">
      <div><dt>{WG.fig.prs}</dt><dd class="num">{n0(page.openPrs)}</dd></div>
      <div><dt>{WG.fig.issues}</dt><dd class="num">{n0(page.openIssues)}</dd></div>
      <div><dt>{WG.fig.stars}</dt><dd class="num">{n0(page.stars)}</dd></div>
      <div><dt>{WG.fig.forks}</dt><dd class="num">{n0(page.forks)}</dd></div>
    </dl>
    <div class="gkeys">
      {#if lists}<button class="btn out k" onclick={() => r.pick('prs')}><Icon name="git-pull-request" size={15} />{WG.tabs.prs}</button>
      <button class="btn out k" onclick={() => r.pick('issues')}><Icon name="circle-dot" size={15} />{WG.tabs.issues}</button>
      <button class="btn out k" onclick={() => openLink(page!.url)}><Icon name="external-link" size={15} />{WG.openOnGithub}</button>{/if}
    </div>
    <h4 class="hd"><Icon name="book-open" size={14} />{WG.readme}</h4>
    {#if page.readme}<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="greadme" onclickcapture={toHeading}>{#each parts.slice(0, upto) as part, i (i)}<Markdown text={part} repo={page.repo} />{/each}</div>{:else}<p class="gempty">{WG.noReadme}</p>{/if}
  {:else if problem && !phone && (r.tab === 'prs' || r.tab === 'issues') && r.problem[r.tab]}
    <!-- The list beside it says it already, with its key: one help, not two. -->
    <p class="gnote">{r.ghWords(problem, where)}</p>
  {:else if problem}
    <GhProblem p={problem} {where} touch={phone} />
  {/if}
</div>
