<script lang="ts">
  // The thread's folder as a tree (PANELS-03): a filter box; the agents' instruction files at the top (CLAUDE.md and
  // AGENTS.md, there or to be made); what this thread changed, marked as the review marks it; then every file, a folder
  // read as it opens, folders first. A folder of thousands comes a page at a time, and only the rows in view are drawn.
  // ↑ ↓ move, → opens a folder, ← closes it or goes to its folder, Enter opens.
  import Icon from '../../ui/Icon.svelte';
  import FileBadge from '../FileBadge.svelte';
  import Win from './Win.svelte';
  import InlineDiff from '../thread/InlineDiff.svelte';
  import { FilesCtl, baseName, dirOf, draftKey, drafts, isMarkdown, isPicture, type Row } from './files.svelte';
  import { WF } from './words-files';

  let { ctl, touch = false, onopen }: { ctl: FilesCtl; touch?: boolean; onopen: (path: string) => void } = $props();
  const H = $derived(touch ? 44 : 30);
  let scroller: HTMLElement | undefined = $state();
  let list: Win<Row> | undefined = $state();
  let field: HTMLInputElement | undefined = $state();
  const rows = $derived(ctl.rows);
  let preview = $state<string>();
  let height = $state(0);
  const index = $derived(preview ? rows.findIndex(r => r.k === 'changed' && r.path === preview) : -1);
  const extra = $derived(index >= 0 ? { index, height } : undefined);
  const n = new Intl.NumberFormat();

  function input(v: string) {
    ctl.filter = v;
    void ctl.search(v);
  }
  function clear() {
    input('');
    field?.focus();
  }
  /** A long folder cut to its first and last two folders (compose/…/ui/usage/), as the review cuts it. */
  function shortDir(p: string) {
    const d = dirOf(p);
    if (!d) return '';
    const parts = d.split('/');
    return (parts.length > 4 ? [parts[0], '…', ...parts.slice(-2)] : parts).join('/') + '/';
  }
  function icon(p: string) {
    return isPicture(p) ? 'image' : isMarkdown(p) || /\.(txt|log)$/i.test(p) ? 'file-text' : 'file';
  }
  function press(r: Row) {
    if (r.k === 'dir') ctl.toggle(r.path);
    else if (r.k === 'file' || r.k === 'changed' || r.k === 'hit') onopen(r.path);
    else if (r.k === 'instr') onopen(r.name);
    else if (r.k === 'more' && r.dir === '\0changed') ctl.allChanged = true;
    else if (r.k === 'more') void ctl.load(r.dir, ctl.folders.get(r.dir)?.entries.length ?? 0);
    else if (r.k === 'note' && r.retry !== undefined) void ctl.load(r.retry);
  }
  const pressable = (r: Row) => r.k !== 'head' && r.k !== 'out' && !(r.k === 'note' && r.retry === undefined);

  /** Moves the keyboard's focus to the pressable row `d` rows on, putting it in view first. */
  function step(from: number, d: number) {
    let i = from;
    do i += d;
    while (i >= 0 && i < rows.length && !pressable(rows[i]));
    if (i < 0 || i >= rows.length) return;
    list?.reveal(i);
    requestAnimationFrame(() => scroller?.querySelector<HTMLElement>(`[data-ri="${i}"]`)?.focus());
  }
  function keydown(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t === field) {
      if (e.key === 'ArrowDown') {
        e.preventDefault();
        step(-1, 1);
      } else if (e.key === 'Escape' && ctl.filter) {
        e.preventDefault();
        clear();
      }
      return;
    }
    const at = Number(t.dataset?.ri ?? -1);
    if (at < 0) return;
    const r = rows[at];
    const k = e.key;
    if (k === 'ArrowDown' || k === 'j') step(at, 1);
    else if (k === 'ArrowUp' || k === 'k') {
      if (rows.slice(0, at).some(pressable)) step(at, -1);
      else field?.focus();
    } else if (r?.k === 'changed' && k === 'ArrowRight') preview = r.path;
    else if (r?.k === 'changed' && k === 'ArrowLeft' && preview === r.path) preview = undefined;
    else if (k === 'ArrowRight' && r?.k === 'dir' && !r.open) ctl.toggle(r.path);
    else if (k === 'ArrowLeft' && r?.k === 'dir' && r.open) ctl.toggle(r.path);
    else if (k === 'ArrowLeft' && r && 'path' in r && dirOf(r.path)) {
      const up = rows.findIndex((x) => x.k === 'dir' && x.path === dirOf(r.path));
      if (up >= 0) step(up + 1, -1);
    } else return;
    e.preventDefault();
  }
  const top = $derived(ctl.folders.get(''));
  const noFolder = $derived(!!ctl.problem && ctl.problem.includes('no folder'));
</script>

<div class="fstree" class:touch onkeydown={keydown} role="presentation">
  <div class="fsfilter">
    <Icon name="search" size={touch ? 16 : 14} />
    <input
      bind:this={field}
      value={ctl.filter}
      placeholder={WF.filter}
      aria-label={WF.filter}
      spellcheck="false"
      autocomplete="off"
      autocapitalize="off"
      oninput={(e) => input((e.currentTarget as HTMLInputElement).value)}
    />
    {#if ctl.filter}<button class="ib k fsclr" aria-label={WF.clearFilter} data-tip={WF.clearFilter} onclick={clear}><Icon name="x" size={14} /></button>{/if}
  </div>
  <div class="fsrows" bind:this={scroller}>
    {#if ctl.problem && !top?.entries.length}
      <div class="fsempty bad">
        <Icon name="folder" size={22} />
        <b>{noFolder ? WF.noFolder : WF.failed}</b>
        <span>{noFolder ? WF.noFolderHelp : ctl.problem}</span>
        <button class="btn out k" onclick={() => void ctl.load('')}>{WF.tryAgain}</button>
      </div>
    {:else if !top}
      <p class="fswait">{WF.loading}</p>
    {:else}
      {#if ctl.filter.trim() && !ctl.hits.length && !ctl.searching}<p class="fswait">{WF.filterNone(ctl.filter.trim())}</p>{/if}
      <Win bind:this={list} items={rows} h={H} {extra} {scroller} key={(r) => r.key} label={WF.files} role="list">
        {#snippet row(r, i)}
          {#if r.k === 'head'}
            <div class="fsh" role="presentation"><span>{r.text === 'instructions' ? WF.instructions : r.text === 'changed' ? WF.changed : WF.all}</span>{#if r.count !== undefined}<span class="num">{n.format(r.count)}</span>{/if}</div>
          {:else if r.k === 'out'}
            <div class="fsr out" style:--d={r.depth} data-tip={WF.outsideLink} role="listitem"><span class="tw"></span><Icon name="link" size={15} /><span class="nm ell bidi">{r.name}</span></div>
          {:else if r.k === 'note'}
            {#if r.retry !== undefined}
              <button class="fsr note k" style:--d={r.depth} data-ri={i} onclick={() => press(r)}><span class="tw"></span><span class="ell">{WF.failed} {WF.tryAgain}</span></button>
            {:else}
              <div class="fsr note" style:--d={r.depth} role="listitem"><span class="tw"></span><span class="ell">{r.text === 'empty' ? WF.empty : WF.loading}</span></div>
            {/if}
          {:else if r.k === 'more'}
            <button class="fsr more k" style:--d={r.depth} data-ri={i} onclick={() => press(r)}><span class="tw"></span><Icon name="chevron-down" size={14} /><span class="ell">{r.dir === '\0changed' ? WF.showAll(r.left + 20) : WF.showMore(r.left)}</span></button>
          {:else}
            <button
              class="fsr k"
              class:with-diff={r.k === 'changed'}
              class:dir={r.k === 'dir'}
              style:--d={'depth' in r ? r.depth : 0}
              data-ri={i}
              aria-expanded={r.k === 'dir' ? r.open : undefined}
              data-tip={r.k === 'changed' || r.k === 'hit' ? r.path : r.k === 'instr' && !r.there ? WF.create(r.name) : undefined}
              aria-label={r.k === 'instr' && !r.there ? `${r.name}. ${WF.notYet}. ${WF.create(r.name)}.` : undefined}
              onclick={() => press(r)}
            >
              {#if r.k === 'dir'}
                <span class="tw" class:open={r.open}><Icon name="chevron-right" size={13} /></span><Icon name={r.open ? 'folder-open' : 'folder'} size={15} /><span class="nm ell bidi">{r.name}</span>{#if r.changed}<i class="cdot" aria-label={WF.changed}></i>{/if}
              {:else if r.k === 'file'}
                <span class="tw"></span><Icon name={icon(r.path)} size={15} /><span class="nm ell bidi">{r.name}</span>{#if drafts.has(draftKey(ctl.id, r.path))}<span class="fsun">{WF.unsaved}</span>{/if}{#if r.status}<FileBadge status={r.status} />{/if}
              {:else if r.k === 'instr'}
                <Icon name="file-text" size={15} /><span class="nm ell" class:gone={!r.there}>{r.name}</span>{#if drafts.has(draftKey(ctl.id, r.name))}<span class="fsun">{WF.unsaved}</span>{/if}{#if !r.there}<span class="fsnot">{WF.notYet}</span><Icon name="file-plus" size={15} class="fsmk" />{/if}
              {:else}
                {@const p = r.path}
                {#if r.status}<FileBadge status={r.status} />{:else}<Icon name={icon(p)} size={15} />{/if}<span class="pth bidi"><span class="d">{shortDir(p)}</span><span class="nm">{baseName(p)}</span></span>{#if r.k === 'changed'}<span class="cnt num"><span class="ad">+{r.add}</span> <span class="dl">−{r.del}</span></span>{/if}
              {/if}
            </button>
            {#if r.k === 'changed'}
              {@const file = ctl.changed.get(r.path)}
              <button class="diff-toggle k" aria-expanded={preview === r.path} data-ri={i}
                aria-label={'Changes in ' + r.path} onclick={() => preview = preview === r.path ? undefined : r.path}>
                <Icon name={preview === r.path ? 'chevron-down' : 'chevron-right'} size={15} />
              </button>
              {#if file && preview === r.path}
                <div class="file-preview" bind:clientHeight={height}>
                  <InlineDiff id={ctl.id} {file} />
                </div>
              {/if}
            {/if}
          {/if}
        {/snippet}
      </Win>
      {#if ctl.filter.trim() && ctl.hitsCut}<p class="fswait">{WF.filterCut}</p>{/if}
      {#if !ctl.filter.trim() && !ctl.changed.size && ctl.review}<span class="sr">{WF.noChanges}</span>{/if}
    {/if}
  </div>
</div>

<style>
  .fstree .fsr.with-diff { width:calc(100% - 46px); padding-inline-end:4px; }
  .fstree.touch .fsr.with-diff { width:calc(100% - 60px); }
  .diff-toggle { position:absolute; top:0; inset-inline-end:6px; height:100%; width:34px; display:grid; place-items:center; color:var(--color-m1); background:none; border:0; border-radius:var(--radius-7); }
  .touch .diff-toggle { width:44px; }
  .diff-toggle[aria-expanded=true] { background:var(--color-acc-pale); color:var(--color-acc-tx); }
  .file-preview { margin-inline:6px; font:400 12px/1.5 var(--font-sans); color:var(--color-m1); }
  .file-preview :global(.adiff) { max-height:min(260px, 40dvh); }
</style>
