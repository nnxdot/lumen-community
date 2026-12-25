<script lang="ts">
  // The Repository place (docs/GITHUB.md; PANELS-13 to 22): a project's branches, history, pull requests, issues and
  // stashes, and a stopped merge's conflicts. On a computer it takes the list's and the detail's places: the lists on
  // the left, the item open on the right. On a Fold, the lists are the left page and the item the right (`list`,
  // `detail`). On a phone (`all`), the lists are a page and an item a page over it. Loaded when first opened.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import { repoOf } from './repo.svelte';
  import { slideIn } from '../../phone/phone-root';
  import GitList from './GitList.svelte';
  import GitDetail from './GitDetail.svelte';
  import ListFoot from '../../places/ListFoot.svelte';

  let { part = 'all', showSideKey = false }: { part?: 'all' | 'list' | 'detail'; showSideKey?: boolean } = $props();
  const app = useApp();
  const r = repoOf(app);
  const phone = $derived(app.layout === 'phone');
  onMount(() => {
    if (part === 'list') return;
    // Back on a phone (and the system's Back): an item to the lists, then out of the place.
    app.gitBack = () => {
      if (phone && r.item) return void (r.item = null), true;
      return false;
    };
    // The engine says when a project's git changed (a run, a commit, a switch) and when GitHub's sign-in moved on.
    const off = app.engine.listen((f) => {
      if (f.event === 'git' && f.data.projectId === r.projectId) {
        // Local git changes don't change GitHub lists or their cursors.
        if (r.tab !== 'prs' && r.tab !== 'issues') void r.load(r.tab, true);
        void r.readConflicts();
      } else if (f.event === 'github' && f.data.status.signIn?.state === 'signed-in' && (r.tab === 'prs' || r.tab === 'issues')) void r.load(r.tab, true);
    });
    return () => {
      app.gitBack = undefined;
      off();
    };
  });
  $effect(() => {
    if (part === 'list') return;
    app.gitDepth = phone && r.item ? 1 : 0;
    return () => (app.gitDepth = 0);
  });
  // A phone's slide between the lists and an item: in from the right going in, from the left coming back.
  let was = 0;
  let dir = $state(0);
  $effect.pre(() => {
    const d = r.item ? 1 : 0;
    dir = d > was ? 1 : d < was ? -1 : 0;
    was = d;
  });
</script>

{#if part === 'list'}
  <div class="gfold">{#if r.projectId}<GitList fold />{/if}</div>
{:else if part === 'detail'}
  {#if r.projectId}<GitDetail fold />{/if}
{:else if phone}
  {#if r.projectId}{#key !!r.item}<div class="gpg" use:slideIn={dir}>{#if r.item}<GitDetail phone />{:else}<GitList phone />{/if}</div>{/key}{/if}
{:else}
  <section class="gplace" aria-label={r.project?.name}>
    <div class="gcol">{#if r.projectId}<GitList {showSideKey} />{/if}<ListFoot /></div>
    <div class="gright">{#if r.projectId}<GitDetail />{/if}</div>
  </section>
{/if}
