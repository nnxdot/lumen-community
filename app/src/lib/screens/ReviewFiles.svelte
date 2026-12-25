<script lang="ts">
  // While she reviews, the middle column is the changed files (polish10-mine/pB): Back to the list, how far through
  // she is, the files grouped by folder, each with its letter, its comments, its counts and whether it is viewed; the
  // keys in its footer. On the Fold it is the left page, in the same place as the list.
  import Widgets from '../addons/screens/Widgets.svelte';
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import { dragRegion } from '../shell/window.svelte';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';
  import FileBadge from './FileBadge.svelte';
  import { navFor, nameOf } from '../review/nav.svelte';
  import { W, n0 } from '../words';
  import { WLB } from './words-labels';
  import { WRG } from '../words-review';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  const rv = $derived(app.review);
  const nav = $derived(rv ? navFor(app, rv) : null);
  const n = $derived(rv?.review?.files.length ?? 0);
  const pct = $derived(n ? (rv!.viewedCount ? Math.max(4, (100 * rv!.viewedCount) / n) : 0) : 0);
  // Another place picked (the sidebar, the Fold's rail): the list comes back.
  const navAt = untrack(() => app.nav);
  $effect(() => {
    if (app.nav !== navAt) untrack(() => rv && (rv.filesOn = false));
  });
  // The row being read stays in view when J and K move past the column's edge.
  let list: HTMLDivElement | undefined = $state();
  $effect(() => {
    const cur = nav?.cur;
    if (!cur || !list) return;
    const el = list.querySelector<HTMLElement>(`[data-path="${CSS.escape(cur)}"]`);
    el?.scrollIntoView({ block: 'nearest' });
  });
</script>

{#if rv && nav}
  <section class="lst rvf" class:fold aria-label={WRG.filesOf}>
    <div class="lh" data-tauri-drag-region={dragRegion}>
      <button class="ib k" aria-label={WRG.backToList} data-tip={WRG.backToList} onclick={() => (rv.filesOn = false)}><Icon name="chevron-left" /></button>
      <h1 class="lhh ell">{WRG.changes}</h1>
      <span class="rvf-n num">{WRG.files(n)}</span>
    </div>
    <div class="rvf-prog">
      <span class="vbar" aria-hidden="true"><b style:width="{pct}%"></b></span>
      <span class="vprog-t">{W.viewedOf(rv.viewedCount, n)}</span>
    </div>
    <Widgets location="review" snapshot={{files:n,viewed:rv.viewedCount}} />
    <div class="rvf-list" bind:this={list} role="list">
      {#each nav.groups as g (g.dir)}
        <div class="rvf-gh mono ell" role="presentation" title={g.dir || undefined}>{g.label}</div>
        {#each g.files as f (f.file.path)}
          {@const c = nav.comments.get(f.file.path) ?? 0}
          <div class="rvf-row" class:on={nav.cur === f.file.path} data-path={f.file.path} data-cx="f:{f.file.path}" role="listitem">
            <button class="rvf-pick k" aria-current={nav.cur === f.file.path ? 'true' : undefined} title={f.file.path} onclick={() => nav.select(f.file.path)}>
              <FileBadge status={f.file.status} />
              <span class="rvf-name ell bidi">{nameOf(f.file.path)}</span>
              {#if c}<span class="rvf-c" aria-label={WRG.comments(c)}><Icon name="message-square" size={13} />{n0(c)}</span>{/if}
              {#if !f.file.binary}<span class="rvf-ct num"><span class="ad">+{n0(f.file.add)}</span>{#if f.file.del}<span class="rm">−{n0(f.file.del)}</span>{/if}</span>{/if}
            </button>
            <button class="rvf-v k" class:on={f.file.viewed} role="checkbox" aria-checked={f.file.viewed} aria-label={f.file.viewed ? WRG.viewedTick : WRG.notViewedTick} data-tip={f.file.viewed ? WRG.viewedTick : WRG.notViewedTick} onclick={() => rv.viewed(f.file.path)}>
              {#if f.file.viewed}<Icon name="check" size={11} />{/if}
            </button>
          </div>
        {/each}
      {/each}
    </div>
    {#if !fold}
      <div class="lfoot" aria-label={WLB.keys}>
        <span><Kbd k="↓" /><Kbd k="↑" /> {WRG.kFile}</span>
        <span><Kbd k="Ctrl+Shift+M" /> {WRG.kViewed}</span>
        <span><Kbd k="Ctrl+Shift+L" /> {WRG.kComment}</span>
        <span><Kbd k="Esc" /> {WRG.kList}</span>
      </div>
    {/if}
  </section>
{/if}
