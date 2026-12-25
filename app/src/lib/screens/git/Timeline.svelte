<script lang="ts">
  // A pull request's or an issue's conversation in time order: comments and reviews as cards with their words, commits
  // pushed as one line each.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { age } from '../../time';
  import type { PrEvent } from '../../protocol/types-github';
  import { WG } from './words-git';
  import { ghDoc } from './gh-md';
  import GhAvatar from './GhAvatar.svelte';

  // Round 16 (ghlinks): `repo`, whose `#123` a comment's short form names.
  let { events, repo }: { events: PrEvent[]; repo?: string } = $props();
  const app = useApp();
  const tone = (r?: string) => (r === 'approved' ? 'green' : r === 'changes' ? 'amber' : 'grey');
  // Round 18: a long conversation is drawn a slice at a time (300 comments drawn at once held the screen 300 ms): the
  // first at once, then a few more each turn of the page until all are there; none is ever taken away again.
  const FIRST = 16;
  const MORE = 12;
  let upto = $state(FIRST);
  const shown = $derived(events.length > upto ? events.slice(0, upto) : events);
  $effect(() => {
    if (events.length <= upto) return;
    const t = setTimeout(() => (upto += MORE), 0);
    return () => clearTimeout(t);
  });
</script>

<ol class="gtl">
  {#each shown as e, i (i)}
    {#if e.kind === 'commit'}
      <li class="gtc"><span class="gti"><Icon name="git-commit-horizontal" size={14} /></span><span class="ell"><b>{e.author}</b> {WG.pushed} <span class="mono">{e.short}</span> <span class="bidi">{e.body}</span></span><span class="tm">{age(e.at, app.minute)}</span></li>
    {:else}
      <li class="gte">
        <div class="gtw"><GhAvatar login={e.author} /><b class="ell">{e.author}</b>{#if e.kind === 'review'}<span class="stl {tone(e.review)}">{WG.review[e.review ?? 'none'] || WG.reviewVerb.none}</span>{:else}<span class="gtv">{WG.commented}</span>{/if}<span class="tm">{age(e.at, app.minute)}</span></div>
        {#if e.body}<div class="gtb"><Markdown text={repo ? ghDoc(e.body, repo) : e.body} {repo} /></div>{/if}
      </li>
    {/if}
  {:else}
    <li class="gempty">{WG.noEvents}</li>
  {/each}
</ol>
