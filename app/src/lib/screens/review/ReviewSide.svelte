<script lang="ts">
  // Round 28 (lane review, Sam's 111; drawing r28-notes/30b-review.html, the whole window): Review's part of the list
  // column. Her repositories are the filter (Sam left the choice open; the Coordinator's default, told to her): All
  // repos, then each repository her projects push to, each with how many things there need her. Choosing one shows
  // the page for it beside, and leaves a thread that was open there.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import Count from '../../ui/Count.svelte';
  import { n0 } from '../../words';
  import GhAvatar from '../git/GhAvatar.svelte';
  import { WRV } from '../../words-r28-review';
  import { chooseRepo, rv, sideCounts, watchBoard } from './board.svelte';
  import './review.css';

  const app = useApp();
  // The page beside asks too; one read serves both (board.svelte.ts shares an ask under way).
  // Navigation clears the selection before the board mounts. Remounting the sidebar
  // must not dismiss a thread explicitly chosen from the board.
  onMount(() => watchBoard(app));
  const counts = $derived(sideCounts(app));
  const repos = $derived(rv.board?.repos ?? []);
  const all = $derived(!rv.repo && !app.sel);
</script>

<nav class="rows rvside" aria-label={WRV.repos}>
  <button class="rvsr k" aria-current={all ? 'page' : undefined} onclick={() => chooseRepo(app, null)}>
    <span class="rvsi"><Icon name="layout-grid" size={15} /></span><span class="ell">{WRV.allRepos}</span>{#if counts.all}<span class="rvsk"><Count text={n0(counts.all)} /></span>{/if}
  </button>
  {#each repos as r (r.repo)}
    {@const p = r.projectId ? app.project(r.projectId) : undefined}
    {@const n = counts.by.get(r.repo.toLowerCase()) ?? 0}
    <button class="rvsr k" aria-current={rv.repo === r.repo && !app.sel ? 'page' : undefined} onclick={() => chooseRepo(app, r.repo)}>
      {#if p}<ProjectIcon project={p} size={20} />{:else}<GhAvatar login={r.repo.split('/')[0]} size={20} square />{/if}
      <span class="ell bidi">{r.repo}</span>{#if n}<span class="rvsk"><Count text={n0(n)} /></span>{/if}
    </button>
  {/each}
</nav>
