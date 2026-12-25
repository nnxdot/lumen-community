<script lang="ts">
  // A review on a phone: Files changed with the counts and how many are viewed, every file with its diff (one
  // gutter), Viewed; a comment on a line by tapping its number; at the bottom Comment (a note for the whole review)
  // and Finish review (a sheet).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import VList, { type VListApi } from '../ui/VList.svelte';
  import { onMount } from 'svelte';
  import RevertAsk from '../screens/RevertAsk.svelte';
  import { navFor } from '../review/nav.svelte';
  import { ReviewFiles } from '../state/lazy.svelte';
  import { WRG } from '../words-review';
  import DiffFile from '../screens/DiffFile.svelte';
  import PNav from './PNav.svelte';
  import ReviewStats from '../screens/ReviewStats.svelte';
  import { reviewFor, type FileState } from '../state/review.svelte';
  import { W, n0 } from '../words';
  import { WP } from '../words-phone';

  let { id, fold = false }: { id: string; fold?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  // The page is made per thread, so its review is made once, here.
  // svelte-ignore state_referenced_locally
  const rv = reviewFor(app, id);
  // Round 9: the files in the order the files sheet (and the Fold's left page) groups them.
  const nav = navFor(app, rv);
  const files: FileState[] = $derived(nav.ordered);
  let scroller: HTMLDivElement | undefined = $state();
  let api: VListApi | undefined = $state();
  function reveal(path: string) {
    const i = files.findIndex((f) => f.file.path === path);
    if (i < 0 || !api || !scroller) return;
    api.reveal(i);
    requestAnimationFrame(() => {
      const el = scroller?.querySelector<HTMLElement>(`[data-rvf="${CSS.escape(path)}"]`);
      if (el && scroller) scroller.scrollTop += el.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 8;
    });
  }
  onMount(() => {
    rv.panes++;
    // On the Fold the files take the list's place on the left page.
    if (fold) void ReviewFiles.get();
    nav.reveal = reveal;
    return () => {
      rv.panes--;
      if (nav.reveal === reveal) nav.reveal = null;
    };
  });
  // How far through the review (14): the share of files viewed, for the bar before "1 of 14 viewed".
  const pct = $derived(rv.review?.files.length ? (rv.viewedCount ? Math.max(4, (100 * rv.viewedCount) / rv.review.files.length) : 0) : 0);
</script>

{#if fold}
  <PNav {id} fold />
{:else}
  <div class="pnav">
    <div class="rowx">
      <button class="rb k" aria-label={WP.back} onclick={() => app.back()}><Icon name="chevron-left" size={19} /></button>
      <!-- Room as wide as the files key on the right, so the title stays in the middle. -->
      {#if files.length}<span class="rb rbgap" aria-hidden="true"></span>{/if}
      <span class="ttl">
        <h1 class="ell">{WP.filesChanged}</h1>
        <!-- The counts are the figures right under the bar (round 9): the bar keeps how far through she is. -->
        <small class="ell">{#if s?.change && !rv.review}<span class="ad">+{n0(s.change.add)}</span> <span class="rm">−{n0(s.change.del)}</span>{/if}{#if rv.review}<span class="vbar" aria-hidden="true"><b style:width="{pct}%"></b></span>{W.viewedOf(rv.viewedCount, rv.review.files.length)}{/if}</small>
      </span>
      {#if files.length}<button class="rb k" aria-label={WRG.filesOf} aria-expanded={app.sheet === 'rvfiles'} onclick={() => app.openSheet('rvfiles')}><Icon name="files" size={19} /></button>{/if}
      <button class="rb k" aria-label={W.openThread} onclick={() => app.toThread(id)}><Icon name="message-square-text" size={19} /></button>
    </div>
  </div>
{/if}
<div class="pdet rv" bind:this={scroller}>
  {#if fold && !rv.columnShown}
    <div class="sumrow"><span class="ad">+{n0(s?.change?.add ?? 0)}</span><span class="rm">−{n0(s?.change?.del ?? 0)}</span>{#if !rv.columnShown}<span class="vprog" style="margin-left:auto">{#if rv.review}<span class="vbar" aria-hidden="true"><b style:width="{pct}%"></b></span>{W.viewedOf(rv.viewedCount, rv.review.files.length)}{/if}</span>{/if}</div>
  {/if}
  {#if rv.review && (s?.change || rv.review.files.length)}
    <div class="prstats"><ReviewStats files={rv.review.files.length} add={s?.change?.add ?? 0} del={s?.change?.del ?? 0} commits={s?.worktree && s.ahead !== undefined ? s.ahead : undefined} workedMs={rv.review.workedMs} /></div>
  {/if}
  {#if files.length}
    <VList items={files} key={(f) => f.file.path} estimate={(f) => (f.open ? 46 + Math.min(f.lines.length || Math.min(f.total, 400), 400) * 20 : 46)} {scroller} overscan={600} bind:api>
      {#snippet row(f)}<DiffFile {f} {rv} {scroller} />{/snippet}
    </VList>
  {/if}
  {#if rv.review?.truncated}<div class="nolines">{W.truncated}</div>{/if}
  <div class="padb"></div>
</div>
<div class="pbar"></div>
<button class="pcomment k" aria-expanded={app.sheet === 'comment'} onclick={() => app.openSheet('comment')}><Icon name="message-square" size={18} />{W.comment}</button>
<button class="pfinish k" aria-expanded={app.sheet === 'finish'} onclick={() => app.openSheet('finish')}>{WP.finishReview}<Icon name="chevron-up" size={16} /></button>
<RevertAsk {rv} />
