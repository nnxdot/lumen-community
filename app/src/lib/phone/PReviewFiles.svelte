<script lang="ts">
  // A phone's review: its files as a sheet (round 9, in the spirit of polish10-mine/pB). How far through, the files by
  // folder with their letters, comments, counts and Viewed; a tap goes to the file and closes the sheet.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import FileBadge from '../screens/FileBadge.svelte';
  import { navFor, nameOf } from '../review/nav.svelte';
  import type { ReviewView } from '../state/review.svelte';
  import { W, n0 } from '../words';
  import { WRG } from '../words-review';

  let { rv, onPick }: { rv: ReviewView; onPick: () => void } = $props();
  const app = useApp();
  const nav = $derived(navFor(app, rv));
  const n = $derived(rv.review?.files.length ?? 0);
  const pct = $derived(n ? (rv.viewedCount ? Math.max(4, (100 * rv.viewedCount) / n) : 0) : 0);
</script>

<div class="rvs">
  <div class="rvs-prog"><span class="vbar" aria-hidden="true"><b style:width="{pct}%"></b></span>{W.viewedOf(rv.viewedCount, n)}</div>
  {#each nav.groups as g (g.dir)}
    <div class="rvf-gh mono ell" title={g.dir || undefined}>{g.label}</div>
    {#each g.files as f (f.file.path)}
      {@const c = nav.comments.get(f.file.path) ?? 0}
      <div class="rvf-row" class:on={nav.cur === f.file.path}>
        <button class="rvf-pick k" aria-current={nav.cur === f.file.path ? 'true' : undefined} onclick={() => { onPick(); requestAnimationFrame(() => nav.select(f.file.path)); }}>
          <FileBadge status={f.file.status} />
          <span class="rvf-name ell bidi">{nameOf(f.file.path)}</span>
          {#if c}<span class="rvf-c" aria-label={WRG.comments(c)}><Icon name="message-square" size={14} />{n0(c)}</span>{/if}
          {#if !f.file.binary}<span class="rvf-ct num"><span class="ad">+{n0(f.file.add)}</span>{#if f.file.del}<span class="rm">−{n0(f.file.del)}</span>{/if}</span>{/if}
        </button>
        <button class="rvf-v k" class:on={f.file.viewed} role="checkbox" aria-checked={f.file.viewed} aria-label={f.file.viewed ? WRG.viewedTick : WRG.notViewedTick} onclick={() => rv.viewed(f.file.path)}>
          {#if f.file.viewed}<Icon name="check" size={12} />{/if}
        </button>
      </div>
    {/each}
  {/each}
</div>
