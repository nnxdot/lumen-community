<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // Round 17 (github): a repository's pull requests or issues inside the GitHub pane, open or closed, each row its
  // state in GitHub's colour, its title and number, its author's avatar, its labels and when it last changed; a row
  // opens its page in the pane (Back returns here).
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { age } from '../../time';
  import type { IssueRow, PrRow } from '../../protocol/types-github';
  import type { Repo } from './repo.svelte';
  import { untrack } from 'svelte';
  import { GhPages } from './gh-pages.svelte';
  import GhPager from './GhPager.svelte';
  import { openGh } from './gh-links.svelte';
  import { WGK } from './words-ghlook';
  import { WGL } from './words-ghlinks';
  import GhAvatar from './GhAvatar.svelte';
  import GhLabels from './GhLabels.svelte';
  import './ghlook.css';

  let { repo, prs, name, onFail }: { repo: Repo; prs: boolean; name: string; onFail?: (e: unknown) => void } = $props();
  const app = useApp();
  let open = $state(true);
  const pages = $derived(new GhPages(prs ? 'gh.prs' : 'gh.issues'));
  const rows = $derived(pages.reply && ('prs' in pages.reply ? pages.reply.prs : pages.reply.issues));
  $effect(() => {
    const current = pages;
    const state = open ? 'open' : prs ? 'done' : 'closed';
    const place = repo.place;
    untrack(() => void current.start(app, place, state, (e) => onFail?.(e)));
    return () => current.reset();
  });
  const stateOf = (x: PrRow | IssueRow) => ('state' in x ? x.state : x.open ? 'open' : 'closed');
  const icon = (x: PrRow | IssueRow) => {
    const s = stateOf(x);
    if ('state' in x) return s === 'merged' ? 'git-merge' : s === 'closed' ? 'git-pull-request-closed' : s === 'draft' ? 'git-pull-request-draft' : 'git-pull-request';
    return s === 'open' ? 'circle-dot' : 'circle-check';
  };
  // Closed issues share the merged tone.
  const tone = (x: PrRow | IssueRow) => {
    const s = stateOf(x);
    return s === 'open' ? 'open' : s === 'merged' || (!('state' in x) && s === 'closed') ? 'merged' : s === 'draft' ? 'draft' : 'closed';
  };
  function go(x: PrRow | IssueRow, e: MouseEvent) {
    openGh(app, { repo: name, k: prs ? 'pr' : 'issue', n: x.number, href: x.url }, e.currentTarget as Element);
  }
</script>

<div class="gpage ghlist">
  <div class="ghseg" role="group" aria-label={prs ? WGK.prs : WGK.issues}>
    <button class="k" aria-pressed={open} onclick={() => (open = true)}>{WGK.open}</button>
    <button class="k" aria-pressed={!open} onclick={() => (open = false)}>{WGK.closed}</button>
  </div>
  {#if !rows}
    <GitSkeleton label={WGL.reading} />
  {:else if !rows.length}
    <p class="gempty">{WGK.none(open, prs)}</p>
  {:else}
    <ul class="ghrows">
      {#each rows as x (x.number)}
        <li>
          <button class="ghrow k" onclick={(e) => go(x, e)}>
            <span class="ghst {tone(x)}" role="img" aria-label={WGK.state[stateOf(x)] ?? ''}><Icon name={icon(x)} size={15} /></span>
            <span class="ghrt"><span class="ghrtt bidi">{x.title}</span><GhLabels tags={x.tags} names={'labels' in x ? x.labels : []} /><small class="ell">#{x.number} · {x.author} · {age(x.at, app.minute)}</small></span>
            <GhAvatar login={x.author} size={20} />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <GhPager page={pages.page} more={!!pages.reply?.next} busy={pages.busy} move={(forward) => pages.move(forward)} first=".ghrow" />
</div>
