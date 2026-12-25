<script lang="ts">
  // The item open in the Repository place: the repository's own page when nothing is picked, or a branch, a commit, a
  // pull request, an issue, a stash or a stopped merge's conflicts. A computer's detail column, a Fold's right page, a
  // phone's page over the lists (with Back).
  import { useApp } from '../../state/context';
  import { dragRegion } from '../../shell/window.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { repoOf } from './repo.svelte';
  import { WG } from './words-git';
  import RepoPage from './RepoPage.svelte';
  import BranchPage from './BranchPage.svelte';
  import CommitPage from './CommitPage.svelte';
  import PrPage from './PrPage.svelte';
  import IssuePage from './IssuePage.svelte';
  import StashPage from './StashPage.svelte';
  import ConflictsPage from './ConflictsPage.svelte';

  let { phone = false, fold = false }: { phone?: boolean; fold?: boolean } = $props();
  const app = useApp();
  const r = repoOf(app);
  const it = $derived(r.item);
  // What the page is, for its bar: short, as the page's own head says the rest (a commit's subject, a branch's name).
  const title = $derived.by(() => {
    if (!it || it.k === 'repo') return r.repoName ?? r.project?.name ?? WG.place;
    if (it.k === 'branch') return WG.tabs.branches;
    if (it.k === 'commit') return `${WG.commit} ${r.history?.find((c) => c.id === it.id)?.short ?? it.id.slice(0, 7)}`;
    if (it.k === 'pr') return `${WG.tabs.prs} · #${it.n}`;
    if (it.k === 'issue') return `${WG.tabs.issues} · #${it.n}`;
    if (it.k === 'stash') return WG.tabs.stashes;
    return WG.resolveTitle;
  });
</script>

{#if phone}
  <div class="pnav">
    <div class="rowx">
      <button class="rb k" aria-label={WG.back} onclick={() => (r.item = null)}><Icon name="chevron-left" size={19} /></button>
      <span class="mid ell bidi">{title}</span>
      <span class="grbsp" aria-hidden="true"></span>
    </div>
  </div>
{:else if fold}
  <div class="pnav">
    <div class="rowx"><span class="mid ell bidi gfoldt">{title}</span></div>
  </div>
{:else}
  <div class="dh gdh" data-tauri-drag-region={dragRegion}>
    <span class="crumb ell"><span class="bidi">{r.project?.name}</span><Icon name="chevron-right" size={13} /><span class="ell bidi">{title}</span></span>
  </div>
{/if}
<div class="gd" class:pdet={phone || fold}>
  {#key JSON.stringify(it)}
    {#if !it || it.k === 'repo'}
      <RepoPage {phone} />
    {:else if it.k === 'branch'}
      <BranchPage name={it.name} {phone} />
    {:else if it.k === 'commit'}
      <CommitPage id={it.id} {phone} />
    {:else if it.k === 'pr'}
      <PrPage n={it.n} {phone} />
    {:else if it.k === 'issue'}
      <IssuePage n={it.n} {phone} />
    {:else if it.k === 'stash'}
      <StashPage id={it.id} {phone} />
    {:else}
      <ConflictsPage {phone} />
    {/if}
  {/key}
</div>
