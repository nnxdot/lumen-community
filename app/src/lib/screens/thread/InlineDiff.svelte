<script lang="ts">
  import type { ReviewFile, DiffLine } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { W, n0 } from '../../words';
  import AskDiff from '../cards/AskDiff.svelte';

  let { id, file }: { id: string; file: ReviewFile } = $props();
  const app = useApp();
  const limit = 80;
  let from = $state(0);
  let retry = $state(0);
  let page = $state.raw<{ start: number; lines: DiffLine[]; total: number }>();
  let failed = $state(false);
  let loading = $state(false);
  // Keep the controls mounted during paging. A late result must never replace
  // a newer page or a different revision of the same file.
  $effect(() => {
    void retry;
    const path = file.path;
    if (file.binary || !file.lines) return;
    let active = true;
    const start = from;
    failed = false;
    loading = true;
    void app.engine.reviewLines({ threadId:id, path, from:start, limit }).then(r => {
      if (!active) return;
      loading = false;
      if (start && start >= r.total) from = 0;
      else if (!r.lines.length && r.total) failed = true;
      else page = { start, lines:r.lines, total:r.total };
    }, () => {
      if (active) { failed = true; loading = false; }
    });
    return () => { active = false; };
  });
</script>

{#if file.from}<p class="bidi">{W.renamedFrom(file.from)}</p>{/if}
{#if file.binary}<p>{W.binary}</p>
{:else if !file.lines}<p>{W.noLines}</p>
{:else if failed}<p role="status">Couldn’t load diff. <button class="lk k" onclick={() => retry++}>{W.retry}</button></p>
{:else if page}
  {@const end = page.start + page.lines.length}
  <div aria-busy={loading}>
    {#if page.lines.length}
      {#key page.start}
        <AskDiff lines={page.lines} phone={app.layout !== 'computer'} file={file.path} />
      {/key}
    {:else}<p>{W.noLines}</p>{/if}
    {#if page.start || page.total > page.lines.length}
      <div class="pages">
        <button class="lk k" data-hold aria-disabled={loading || !page.start}
          onclick={() => { if (!loading && page?.start) from = Math.max(0, page.start - limit); }}>Previous</button>
        <span aria-live="polite">{loading ? 'Loading…' : n0(page.start + 1) + '–' + n0(end) + ' / ' + n0(page.total)}</span>
        <button class="lk k" data-hold aria-disabled={loading || end >= page.total}
          onclick={() => { if (!loading && page && end < page.total) from = end; }}>Next</button>
      </div>
    {/if}
  </div>
{:else}<p role="status">Loading diff…</p>{/if}

<style>
  p { padding:8px 12px; margin:0; overflow-wrap:anywhere; }
  .pages { display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:6px; padding-inline:10px; font-size:12px; }
  .pages button { min-height:44px; }
  .pages button[aria-disabled=true] { color:var(--color-m2); cursor:default; }
</style>
