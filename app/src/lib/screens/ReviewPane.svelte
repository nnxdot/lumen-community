<script lang="ts">
  // A review: what the agent says it did, the files it changed with their diffs, Viewed, comments, and sending
  // the comments back to the agent as one message.
  import { useApp } from '../state/context';
  import { HeadWork, ReviewFiles } from '../state/lazy.svelte';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';
  import VList, { type VListApi } from '../ui/VList.svelte';
  import Path from '../ui/Path.svelte';
  import Markdown from '../markdown/Markdown.svelte';
  import DetailHead from './DetailHead.svelte';
  import DiffFile from './DiffFile.svelte';
  import Conversation from './Conversation.svelte';
  import Composer from './Composer.svelte';
  import { reviewFor, type FileState } from '../state/review.svelte';
  import ReviewGit from './ReviewGit.svelte';
  import ReviewTabs from './ReviewTabs.svelte';
  import ReviewStats from './ReviewStats.svelte';
  import FileBadge from './FileBadge.svelte';
  import DiffSquares from '../ui/DiffSquares.svelte';
  import { onMount, tick } from 'svelte';
  import RevertAsk from './RevertAsk.svelte';
  // GITHUB.md (PANELS-15): a stopped merge's banner over the changes.
  import ConflictNote from './git/ConflictNote.svelte';
  import { diff, navFor, setMode } from '../review/nav.svelte';
  import { WRG } from '../words-review';
  import { KEY_ICON, W, dot, n0 } from '../words';
  import { WW } from '../words-work';

  let { id }: { id: string } = $props();
  const app = useApp();
  let dock = $state<import('svelte').Snippet>();
  // Round 2's chips and menu items in the top bar come with a thread or a review.
  void HeadWork.get();
  const s = $derived(app.shells.get(id));
  // The pane is made per thread (keyed by id), so its review is made once, here.
  // svelte-ignore state_referenced_locally
  const rv = reviewFor(app, id);
  const name = $derived(app.agentName(s?.agentId));
  type Tab = 'summary' | 'changes' | 'thread' | 'commits' | 'checks';
  // Round 20 (readyview): opened on the tab this device chose for a ready thread (Changes, Commits or Checks; where
  // the chosen tab is missing the thread opens instead, Detail.svelte), and on Changes when "Review the changes" asked.
  // svelte-ignore state_referenced_locally
  const first = app.readyOpens(id);
  let tab = $state<Tab>(first === 'commits' || first === 'checks' ? first : 'changes');
  // "Review the changes" pressed while the review shows (its Thread tab has the key): back to its changes.
  // svelte-ignore state_referenced_locally
  let seenAsk = app.reviewAsk?.n ?? 0;
  $effect(() => {
    const a = app.reviewAsk;
    if (!a || a.id !== id || a.n === seenAsk) return;
    seenAsk = a.n;
    tab = 'changes';
  });
  // The tabs' icons (49): lines, a file's diff, a commit, a check, a bubble.
  const TAB_ICON: Record<Tab, string> = { summary: 'align-left', changes: 'file-diff', commits: 'git-commit-horizontal', checks: 'circle-check', thread: 'message-square' };
  // A tab clicked with the pointer moves the underline to it (56): it slides and resizes by transform in 200 ms. A tab
  // chosen by a key changes at once, and so does everything under reduced motion. Nothing runs between two clicks.
  let tabsEl: HTMLDivElement | undefined = $state();
  let ul: HTMLElement | undefined = $state();
  let sliding = $state(false);
  let slide: Animation | undefined;
  async function pick(t: Tab, e: MouseEvent) {
    if (t === tab) return;
    const from = tabsEl?.querySelector<HTMLElement>('[role=tab].on');
    const pointer = e.detail > 0 && document.documentElement.dataset.effects !== 'off'
      && document.documentElement.dataset.lookMotion !== 'dissolve' && !matchMedia('(prefers-reduced-motion: reduce)').matches;
    slide?.cancel();
    tab = t;
    if (!pointer || !from || !ul) return;
    await tick();
    const to = tabsEl?.querySelector<HTMLElement>('[role=tab].on');
    if (!to || !ul || tab !== t) return;
    tabsEl?.parentElement?.querySelector<HTMLElement>(':scope > .db:not(.conv)')?.animate?.(
      [{ opacity: .45 }, { opacity: 1 }], { duration: 200, easing: 'ease-out' });
    ul.style.left = `${from.offsetLeft}px`;
    ul.style.width = `${from.offsetWidth}px`;
    sliding = true;
    slide = ul.animate([{ transform: 'none' }, { transform: `translateX(${to.offsetLeft - from.offsetLeft}px) scaleX(${to.offsetWidth / Math.max(1, from.offsetWidth)})` }], { duration: 200, easing: 'cubic-bezier(.23,1,.32,1)', fill: 'forwards' });
    const me = slide;
    const end = () => {
      if (slide !== me) return;
      sliding = false;
      slide = undefined;
      me.cancel();
    };
    me.onfinish = end;
    me.oncancel = end;
  }
  // Round 2: the git keys where the engine has them and the project is a repository.
  const tabsHere = $derived(app.reviewTabsOf(id));
  const git = $derived(tabsHere.commits);
  const showChecks = $derived(tabsHere.checks);
  // Round 9: the files in the order the files column groups them, which takes the list's place while this shows.
  const nav = navFor(app, rv);
  const files = $derived(nav.ordered);
  onMount(() => {
    rv.panes++;
    void ReviewFiles.get();
    return () => {
      rv.panes--;
      if (nav.reveal === reveal) nav.reveal = null;
    };
  });
  $effect(() => {
    if (!nav.cur && files.length) nav.cur = files[0].file.path;
  });
  // A file brought to the top of the pane (picked in the column, J, K, Mark viewed and next): into the list's window
  // first, then its head scrolled to the top. At once: nothing a key causes moves.
  let api: VListApi | undefined = $state();
  let placing = 0;
  function reveal(path: string) {
    const i = files.findIndex((f) => f.file.path === path);
    if (i < 0 || !api || !scroller) return;
    api.reveal(i);
    // Placed again for a few frames while the rows above it are measured (a file just folded by Viewed), then left.
    cancelAnimationFrame(placing);
    let n = 0;
    const go = () => {
      const el = scroller?.querySelector<HTMLElement>(`[data-rvf="${CSS.escape(path)}"]`);
      const d = el && scroller ? el.getBoundingClientRect().top - scroller.getBoundingClientRect().top - 12 : 0;
      if (el && scroller && Math.abs(d) > 1) scroller.scrollTop += d;
      placing = ++n < 6 && (Math.abs(d) > 1 || n < 3) ? requestAnimationFrame(go) : 0;
    };
    placing = requestAnimationFrame(go);
  }
  nav.reveal = reveal;
  // The file in view is the one being read: the first whose head or lines are under the pane's top.
  let reading = 0;
  function onScroll() {
    if (placing || reading || !scroller) return;
    reading = requestAnimationFrame(() => {
      reading = 0;
      if (!scroller) return;
      const top = scroller.getBoundingClientRect().top + 48;
      for (const el of scroller.querySelectorAll<HTMLElement>('[data-rvf]')) {
        if (el.getBoundingClientRect().bottom > top) {
          if (el.dataset.rvf && el.dataset.rvf !== nav.cur) nav.cur = el.dataset.rvf;
          break;
        }
      }
    });
  }
  // Split needs room for two columns of code: the pane's width, read only when it changes.
  let width = $state(0);
  const wide = $derived(app.layout === 'computer' && width >= 560);
  const summary = $derived(app.detail?.id === id ? (app.detail.lastAgent?.text ?? '') : '');
  const count = $derived(rv.comments.size);
  let scroller: HTMLDivElement | undefined = $state();
</script>

<DetailHead {id} chips={!git} list={false}>
  {#snippet keys()}
    {#if git}
      <button class="btn out k" aria-disabled={!count && !rv.note.trim()} data-tip={count ? undefined : W.sendReviewWhy} onclick={() => rv.send()}>
        <Icon name={KEY_ICON.send} size={15} />{W.sendReview(name)}{#if count}{' · '}{n0(count)}{/if}
      </button>
      <ReviewGit {id} files={rv.review?.files ?? []} />
    {:else}
      {#if s && !s.done}<button class="btn out k" onclick={() => app.markDone(id)}>{W.markDone} <Kbd k="Ctrl+Shift+E" /></button>{/if}
      <button class="btn pri k" aria-disabled={!count && !rv.note.trim()} data-tip={count ? undefined : W.sendReviewWhy} onclick={() => rv.send()}>
        <Icon name={KEY_ICON.send} size={15} />{W.sendReview(name)}{#if count}{' · '}{n0(count)}{/if}
      </button>
    {/if}
  {/snippet}
</DetailHead>
<div class="seg2" role="tablist" bind:this={tabsEl} class:sliding>
  <button class="k" class:on={tab === 'summary'} role="tab" aria-selected={tab === 'summary'} onclick={(e) => pick('summary', e)}><Icon name={TAB_ICON.summary} size={14} class="ti" />{W.summary}</button>
  <button class="k" class:on={tab === 'changes'} role="tab" aria-selected={tab === 'changes'} onclick={(e) => pick('changes', e)}>
    <Icon name={TAB_ICON.changes} size={14} class="ti" />{W.changes}{#if s?.change}<span class="ad num">+{n0(s.change.add)}</span><span class="rm num">−{n0(s.change.del)}</span>{/if}
  </button>
  {#if git}<button class="k" class:on={tab === 'commits'} role="tab" aria-selected={tab === 'commits'} onclick={(e) => pick('commits', e)}><Icon name={TAB_ICON.commits} size={14} class="ti" />{WW.commitsTab}{#if s?.ahead}<span class="cnt num">{n0(s.ahead)}</span>{/if}</button>{/if}
  {#if showChecks}<button class="k" class:on={tab === 'checks'} role="tab" aria-selected={tab === 'checks'} onclick={(e) => pick('checks', e)}><Icon name={TAB_ICON.checks} size={14} class="ti" />{WW.checksTab}</button>{/if}
  <button class="k" class:on={tab === 'thread'} role="tab" aria-selected={tab === 'thread'} onclick={(e) => pick('thread', e)}><Icon name={TAB_ICON.thread} size={14} class="ti" />{W.thread}</button>
  <i class="seg-ul" aria-hidden="true" bind:this={ul}></i>
  {#if tab === 'changes' && app.layout === 'computer' && files.length}
    <!-- Unified or Split (SHELL-30), once for the whole review, at the end of its tabs. -->
    <span class="seg3 rv-mode" role="radiogroup" aria-label={WRG.diffAs}>
      <button class="k" class:on={!wide || diff.mode === 'unified'} role="radio" aria-checked={!wide || diff.mode === 'unified'} onclick={() => setMode('unified')}>{WRG.unified}</button>
      <button class="k" class:on={wide && diff.mode === 'split'} role="radio" aria-checked={wide && diff.mode === 'split'} aria-disabled={!wide} data-tip={wide ? undefined : WRG.splitNarrow} onclick={() => wide && setMode('split')}>{WRG.split}</button>
    </span>
  {/if}
</div>
{#if (tab === 'commits' && git) || (tab === 'checks' && showChecks)}
  <ReviewTabs {id} tab={tab === 'checks' ? 'checks' : 'commits'} />
{:else if tab === 'thread'}
  <Conversation {id} bind:dock />
  <div class="cwrap">{@render dock?.()}<Composer {id} /></div>
{:else if tab === 'summary'}
  <div class="db" style="padding-top:14px">
    <div class="in">
      {#if s?.change || rv.review}
        <ReviewStats files={rv.review?.files.length ?? s?.change?.files ?? 0} add={s?.change?.add ?? 0} del={s?.change?.del ?? 0} commits={git && s?.ahead !== undefined ? s.ahead : undefined} workedMs={rv.review?.workedMs} />
      {/if}
      {#if summary}<div class="qq" style="max-width:none"><Markdown thread={id} text={summary} /></div>{/if}
      <h4 class="hd">{W.files}</h4>
      <div class="card">
        {#each rv.allFiles ? files : files.slice(0, 20) as f (f.file.path)}
          <div class="fl"><FileBadge status={f.file.status} /><Path path={f.file.path} /><span class="sp"></span><span class="ad">+{n0(f.file.add)}</span>{#if f.file.del}{' '}<span class="rm">−{n0(f.file.del)}</span>{/if}<DiffSquares add={f.file.add} del={f.file.del} /></div>
        {/each}
        {#if files.length > 20 && !rv.allFiles}
          <button class="fl more k" onclick={() => (rv.allFiles = true)}>{W.showAll(files.length)}</button>
        {/if}
      </div>
      {#if rv.review?.truncated}<div class="emptybox">{W.truncated}</div>{/if}
    </div>
  </div>
{:else}
  <div class="db" style="padding-top:14px" bind:this={scroller} bind:clientWidth={width} onscroll={onScroll}>
    <div class="in" style="max-width:none">
      <ConflictNote {id} />
      <div class="sumrow">
        <span class="chipst rev"><Icon name="circle-check" size={13} />{W.readyToReview}</span>
        {#if app.has('worktrees') && s?.worktree && rv.review}
          <span class="ell" data-tip={WW.worktreeTip(s.worktree.path, s.worktree.base)}>{dot(name, app.modelName(s?.agentId ?? '', s?.model), WW.filesInto(rv.review.files.length))} <span class="mono">{s.worktree.base}</span></span>
        {:else}
          <span class="ell">{dot(name, app.modelName(s?.agentId ?? '', s?.model), rv.review ? W.againstBase(rv.review.files.length, rv.review.base) : undefined)}</span>
        {/if}
        {#if rv.review && !rv.columnShown}
          {@const n = rv.review.files.length}
          <span class="vprog"><span class="vbar" aria-hidden="true"><b style:width="{n ? (rv.viewedCount ? Math.max(4, (100 * rv.viewedCount) / n) : 0) : 0}%"></b></span>{W.viewedOf(rv.viewedCount, n)}</span>
        {/if}
      </div>
      {#if files.length}
        <VList items={files} key={(f) => f.file.path} estimate={(f) => (f.open ? 42 + Math.min(f.lines.length || Math.min(f.total, 400), 400) * 20 : 42) + 12} {scroller} overscan={600} bind:api>
          {#snippet row(f)}<div style="padding-bottom:12px"><DiffFile {f} {rv} {scroller} {wide} /></div>{/snippet}
        </VList>
      {/if}
    </div>
  </div>
  {#if files.length && app.layout === 'computer'}
    <div class="dfoot rvfoot">
      <span class="rvfoot-at">{WRG.fileOf(Math.max(1, nav.index + 1), files.length)}</span>
      {#if !rv.filesOn}<button class="lk k" onclick={() => (rv.filesOn = true)}><Icon name="files" size={14} />{WRG.showFiles}</button>{/if}
      <span class="sp" style="flex:1"></span>
      {#if count}<button class="btn out k" onclick={() => rv.send()}><Icon name={KEY_ICON.send} size={14} />{WRG.sendComments(count, name)}</button>{/if}
      <button class="btn out k" onclick={() => nav.viewedNext()}>{WRG.viewedNext} <Kbd k="Ctrl+Shift+M" cap /></button>
    </div>
  {/if}
{/if}
<RevertAsk {rv} />
