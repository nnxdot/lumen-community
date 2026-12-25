<script lang="ts">
  // One file of a review: its header with Viewed, then its diff. Lines are windowed, so a 4,000-line file keeps
  // only the lines near the screen in the page. A big file stays closed until asked, then loads 400 at a time.
  // Round 9: what the file has staged and its menu (Stage, Revert…) in its header; each hunk's own Stage and Revert
  // (on a finger, its menu); Split, old beside new; a comment drawn under its line with Edit and Remove.
  import type { DiffLine } from '../protocol/types';
  import { useApp } from '../state/context';
  import { commentKey, PAGE, type FileState, type ReviewView } from '../state/review.svelte';
  import { diff, navFor } from '../review/nav.svelte';
  import { open as openMenu } from '../context/open.svelte';
  import Icon from '../ui/Icon.svelte';
  import VList from '../ui/VList.svelte';
  import Path from '../ui/Path.svelte';
  import DiffSquares from '../ui/DiffSquares.svelte';
  import FileBadge from './FileBadge.svelte';
  import CodeLine from '../code/CodeLine.svelte';
  import { pairLines, wordDiff, type Seg } from './wordDiff';
  import { longest } from '../review/width';
  import { W, n0 } from '../words';
  import { WRG } from '../words-review';

  let { f, rv, scroller, wide = false }: { f: FileState; rv: ReviewView; scroller: HTMLElement | undefined; wide?: boolean } = $props();
  const app = useApp();
  const nav = $derived(navFor(app, rv));
  const file = $derived(f.file);
  const big = $derived(f.total > PAGE);
  const left = $derived(Math.max(0, f.total - f.lines.length));
  const touch = $derived(app.layout !== 'computer');
  // Split only where the pane is wide enough for two columns of code (the pane says so).
  const split = $derived(wide && diff.mode === 'split');
  const agent = $derived(app.agentName(app.shells.get(rv.threadId)?.agentId));
  // The hunks' own keys: where the engine can revert or stage, never on a binary file.
  const hunkKeys = $derived((nav.canRevert || nav.canStage) && !file.binary);
  // Round 26 (Sam's 57): one column's lines scroll sideways together, as wide as the longest line loaded (in the mono
  // font's advances, so the width holds still as the windowed rows mount); the numbers and the sign stay at the left.
  const wcols = $derived(f.open && !split ? longest(f.lines) : 0);

  type Row =
    | { k: 'l'; l: DiffLine; i: number }
    | { k: 's'; o?: number; r?: number }
    | { k: 'c'; key: string; line: number; side: 'old' | 'new' }
    | { k: 'more' };
  const rows: Row[] = $derived.by(() => {
    if (!f.open) return [];
    const out: Row[] = [];
    const w = rv.writing;
    const comments = (l: DiffLine) => {
      if (l.kind === 'hunk') return;
      const side = l.kind === 'del' ? 'old' : 'new';
      const n = side === 'old' ? l.old : l.new;
      if (n === undefined) return;
      const key = commentKey(file.path, side, n);
      if (rv.comments.has(key) || w?.key === key) out.push({ k: 'c', key, line: n, side });
    };
    if (!split) {
      f.lines.forEach((l, i) => {
        out.push({ k: 'l', l, i });
        comments(l);
      });
    } else {
      // Old beside new: a run of removed lines beside the run of added lines that follows it, the shorter one padded.
      const L = f.lines;
      for (let i = 0; i < L.length; ) {
        const l = L[i];
        if (l.kind === 'hunk') {
          out.push({ k: 'l', l, i });
          i++;
        } else if (l.kind === 'context') {
          out.push({ k: 's', o: i, r: i });
          comments(l);
          i++;
        } else {
          const dels: number[] = [];
          const adds: number[] = [];
          while (i < L.length && L[i].kind === 'del') dels.push(i++);
          while (i < L.length && L[i].kind === 'add') adds.push(i++);
          for (let k = 0; k < Math.max(dels.length, adds.length); k++) {
            out.push({ k: 's', ...(dels[k] !== undefined ? { o: dels[k] } : {}), ...(adds[k] !== undefined ? { r: adds[k] } : {}) });
            if (dels[k] !== undefined) comments(L[dels[k]]);
            if (adds[k] !== undefined) comments(L[adds[k]]);
          }
        }
      }
    }
    if (left > 0 && f.lines.length) out.push({ k: 'more' });
    return out;
  });
  const estimate = (r: Row) => (r.k === 'l' || r.k === 's' ? 20 : r.k === 'c' ? 110 : 38);
  const key = (r: Row) => (r.k === 'l' ? 'l' + r.i : r.k === 's' ? `s${r.o ?? ''}:${r.r ?? ''}` : r.k === 'c' ? 'c' + r.key : 'more');
  const sign = (k: DiffLine['kind']) => (k === 'add' ? '+' : k === 'del' ? '−' : '');

  // Which words changed (31): each removed line paired with the added line that takes its place, the pairs found once
  // per page of lines, each pair's words compared only when one of its lines is drawn, and kept while the page lasts.
  const pairs = $derived(f.open ? pairLines(f.lines.map((l) => l.kind)) : new Map<number, number>());
  const back = $derived(new Map([...pairs].map(([d, a]) => [a, d])));
  const words = new WeakMap<readonly DiffLine[], Map<number, [Seg[], Seg[]] | null>>();
  function marks(i: number, kind: DiffLine['kind']): Seg[] | null {
    const d = kind === 'del' ? i : kind === 'add' ? back.get(i) : undefined;
    const a = d === undefined ? undefined : pairs.get(d);
    if (d === undefined || a === undefined) return null;
    let m = words.get(f.lines);
    if (!m) words.set(f.lines, (m = new Map()));
    if (!m.has(d)) m.set(d, wordDiff(f.lines[d].text, f.lines[a].text));
    const w = m.get(d);
    return w ? w[kind === 'del' ? 0 : 1] : null;
  }

  function grow(e: Event) {
    const t = e.target as HTMLTextAreaElement;
    t.style.height = 'auto';
    t.style.height = `${Math.min(t.scrollHeight, Math.ceil(13 * 1.45 * 8) + 18)}px`;
  }
  function focusOnMount(node: HTMLTextAreaElement) {
    node.focus({ preventScroll: true });
  }
  /** The file's or a hunk's menu (items.ts), from its key: at the key on a computer, a sheet on a finger. */
  function menu(e: MouseEvent, place: string) {
    const b = e.currentTarget as HTMLElement;
    const el = b.closest<HTMLElement>(`[data-cx="${CSS.escape(place)}"]`);
    if (!el) return;
    const r = b.getBoundingClientRect();
    openMenu(b, el, r.left, r.bottom + 4, touch, e.detail === 0);
  }
  const busyHunk = (i: number) => nav.busy === `${file.path}#${nav.hunk(f, i).index}`;
</script>

<div class="df" class:open={f.open} data-rvf={file.path}>
  <div class="h" data-cx="f:{file.path}">
    <button class="fhd k" aria-expanded={f.open} aria-label={f.open ? W.fold(file.path) : W.unfold(file.path)} onclick={() => rv.toggle(file.path)}>
      <Icon name={f.open ? 'chevron-down' : 'chevron-right'} size={14} /><Path path={file.path} />
    </button>
    <FileBadge status={file.status} />
    <span class="ad">+{n0(file.add)}</span>
    {#if file.del}<span class="rm">−{n0(file.del)}</span>{/if}
    <DiffSquares add={file.add} del={file.del} />
    <span class="sp"></span>
    {#if file.staged && nav.canStage}<span class="stg" class:part={file.staged === 'part'} data-tip={file.staged === 'part' ? WRG.partTip : WRG.stagedTip}>{file.staged === 'part' ? WRG.partStaged : WRG.staged}</span>{/if}
    <button class="vw k" role="checkbox" aria-label="{W.viewed}, {file.path}" aria-checked={file.viewed} onclick={() => rv.viewed(file.path)}>
      <span class="bx" class:on={file.viewed}>{#if file.viewed}<Icon name="check" size={10} />{/if}</span><span class="vl">{W.viewed}</span>
    </button>
    <button class="ib k fmore" aria-label={WRG.more(file.path)} data-tip={W.more} aria-haspopup="menu" onclick={(e) => menu(e, `f:${file.path}`)}><Icon name="ellipsis" size={15} /></button>
  </div>
  {#if file.from && f.open}<div class="nolines">{W.renamedFrom(file.from)}</div>{/if}
  {#if f.open}
    {#if file.binary}
      <div class="nolines">{W.binary}</div>
    {:else if !f.lines.length && !f.loading && f.total === 0}
      <div class="nolines">{W.noLines}</div>
    {:else if !f.lines.length && big}
      <div class="nolines">{W.bigFile(f.total)} <button class="lk k" onclick={() => rv.more(file.path)}>{W.loadDiff}</button></div>
    {:else}
      {#if split}
        <VList items={rows} {key} {estimate} {scroller} {row} overscan={800} />
      {:else}
        <div class="dx" style:--dcols={wcols}>
          <div class="dxi"><div class="dxw" aria-hidden="true"></div><VList items={rows} {key} {estimate} {scroller} {row} overscan={800} /></div>
        </div>
      {/if}
    {/if}
  {:else if big && !file.viewed && !file.binary}
    <div class="nolines">{W.bigFile(f.total)} <button class="lk k" onclick={() => rv.more(file.path)}>{W.loadDiff}</button></div>
  {/if}
</div>

{#snippet num(l: DiffLine, side: 'old' | 'new', cls: string)}
  {@const n = side === 'old' ? l.old : l.new}
  {@const can = n !== undefined && (side === 'new' || l.kind === 'del')}
  <button class="n k {cls}" tabindex="-1" aria-label={W.commentLine} data-tip={W.commentLine} onclick={() => n !== undefined && can && rv.write(file.path, side, n)} disabled={!can}>{n !== undefined ? n0(n) : ''}</button>
{/snippet}

{#snippet hunkRow(l: DiffLine, i: number)}
  {@const h = hunkKeys ? nav.hunk(f, i) : null}
  {@const st = f.staged?.get(i)}
  <div class="dxs"><div class="ln hunk" class:hk={!!h} data-cx={h ? `d:${h.index}:${file.path}` : undefined}>
    <span></span><span></span><span class="sg"></span><code>{l.text}</code>
    {#if h}
      <span class="hks">
        <!-- Only where the file is staged in part: a file staged whole says so once, in its header. -->
        {#if st && nav.canStage && file.staged === 'part'}<span class="hst" class:part={st === 'part'}>{st === 'part' ? WRG.partStaged : WRG.staged}</span>{/if}
        {#if touch}
          <button class="hmore k" aria-label={WRG.hunkMore} aria-haspopup="menu" onclick={(e) => menu(e, `d:${h.index}:${file.path}`)}><Icon name="ellipsis" size={15} /></button>
        {:else}
          {#if nav.canStage && st !== 'part'}<button class="k" aria-busy={busyHunk(i)} data-tip={st === 'all' ? WRG.unstageHunk : WRG.stageHunk} onclick={() => nav.stage(file.path, h, st === 'all')}>{st === 'all' ? WRG.unstage : WRG.stage}</button>{/if}
          {#if nav.canRevert}<button class="k red" data-tip={WRG.revertHunk} onclick={() => nav.askRevert(file.path, h)}>{WRG.revert}…</button>{/if}
        {/if}
      </span>
    {/if}
  </div></div>
{/snippet}

{#snippet row(r: Row)}
  {#if r.k === 'l'}
    {@const l = r.l}
    {#if l.kind === 'hunk'}
      {@render hunkRow(l, r.i)}
    {:else}
      {@const w = l.kind === 'del' || l.kind === 'add' ? marks(r.i, l.kind) : null}
      <div class="ln {l.kind}">
        {@render num(l, 'old', '')}
        {@render num(l, 'new', '')}
        <span class="sg">{sign(l.kind)}</span><code><CodeLine text={l.text} lang={file.path} parts={w ?? undefined} /></code>
      </div>
    {/if}
  {:else if r.k === 's'}
    {@const o = r.o !== undefined ? f.lines[r.o] : undefined}
    {@const n = r.r !== undefined ? f.lines[r.r] : undefined}
    <div class="ln2">
      {#if o}
        {@render num(o, 'old', 'o ' + o.kind)}
        {@const w = o.kind === 'del' && r.o !== undefined ? marks(r.o, 'del') : null}
        <span class="sg o {o.kind}">{o.kind === 'del' ? '−' : ''}</span><code class="o {o.kind}"><CodeLine text={o.text} lang={file.path} parts={w ?? undefined} /></code>
      {:else}
        <span class="gap"></span><span class="gap"></span><span class="gap"></span>
      {/if}
      {#if n}
        <button class="n k r {n.kind}" tabindex="-1" aria-label={W.commentLine} data-tip={W.commentLine} onclick={() => n.new !== undefined && rv.write(file.path, 'new', n.new)} disabled={n.new === undefined}>{n.new !== undefined ? n0(n.new) : ''}</button>
        {@const w = n.kind === 'add' && r.r !== undefined ? marks(r.r, 'add') : null}
        <span class="sg r {n.kind}">{n.kind === 'add' ? '+' : ''}</span><code class="r {n.kind}"><CodeLine text={n.text} lang={file.path} parts={w ?? undefined} /></code>
      {:else}
        <span class="gap mid"></span><span class="gap"></span><span class="gap"></span>
      {/if}
    </div>
  {:else if r.k === 'c'}
    <div class="dxs">
    {#if rv.writing?.key === r.key}
      <div class="cmt">
        <textarea class="ta" bind:value={rv.writing.text} aria-label={W.commentLine} rows="2" oninput={grow} use:focusOnMount
          onkeydown={(e) => { if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); rv.cancel(); } if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) { e.preventDefault(); rv.keep(); } }}></textarea>
        <div class="cb">
          <span class="sp"></span>
          <button class="btn out sm k" onclick={() => rv.cancel()}>{W.cancel}</button>
          <button class="btn pri sm k" aria-disabled={!rv.writing.text.trim()} onclick={() => rv.keep()}>{W.comment}</button>
        </div>
      </div>
    {:else}
      {@const c = rv.comments.get(r.key)}
      {#if c}
        <div class="cmt sent cmt2">
          <span class="who" aria-hidden="true"><Icon name="user" size={14} /></span>
          <div class="say">
            <div class="t bidi">{c.text}</div>
            <div class="m">{WRG.commentOn(c.line, agent)}</div>
          </div>
          <span class="acts">
            <button class="lk k" onclick={() => rv.write(c.path, c.side, c.line)}>{W.edit}</button>
            <button class="lk k" onclick={() => rv.comments.delete(c.key)}>{WRG.remove}</button>
          </span>
        </div>
      {/if}
    {/if}
    </div>
  {:else}
    <div class="nolines dxs"><button class="lk k" onclick={() => rv.more(file.path)}>{W.showMore(Math.min(PAGE, left))}</button> · {W.left(left)}</div>
  {/if}
{/snippet}
