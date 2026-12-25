<script lang="ts">
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import type { RepoSelection, ReposLinesReply, ReposReviewReply } from '../../protocol/types';
  import { targetOf, type Checkout } from './repositories';

  let { id, primary, target, working, committing = $bindable(false) }: {
    id: string; primary: Checkout; target: Checkout; working: boolean; committing: boolean;
  } = $props();
  const app = useApp();
  const destination = $derived({ id, primary: targetOf(primary), target: targetOf(target) });
  let review = $state.raw<ReposReviewReply>();
  let diff = $state.raw<ReposLinesReply>();
  let path = $state('');
  let from = $state(0);
  let selected = $state.raw<RepoSelection[]>([]);
  let message = $state('');
  let error = $state('');
  let confirm = $state(false);
  let progress = $state('');
  let counted = $state(false);
  const pageSize = 100;
  let visible = $state(pageSize);
  const pending = $derived(!!progress || committing);
  const chosen = $derived(selected.some(f => f.path === path));
  const index = $derived(review?.files.find(f => f.path === path));
  const label = $derived(target.name + (review ? ' · ' + review.branch : ''));

  // Only writes lock the parent dialog. A read belongs to this keyed instance,
  // so a late reply cannot unlock or overwrite a different checkout.
  async function action(status: string, work: () => Promise<void>) {
    if (pending) return;
    progress = status;
    error = '';
    try { await work(); }
    catch (e) { error = e instanceof Error ? e.message : String(e); }
    finally { progress = ''; }
  }
  async function refresh() {
    selected = [];
    diff = undefined;
    review = undefined;
    confirm = false;
    visible = pageSize;
    counted = false;
    progress = 'Listing changes…';
    review = await app.engine.call('repos.review', { ...destination, pathsOnly: true });
  }
  function load() {
    void action('Listing changes…', refresh);
  }
  onMount(load);

  function showCounts() {
    void action('Counting lines…', async () => {
      const current = review;
      if (!current) return;
      const result = await app.engine.call('repos.review', destination);
      if (result.head !== current.head || result.branch !== current.branch || result.files.length !== current.files.length
        || result.files.some((file, i) => file.path !== current.files[i].path || file.from !== current.files[i].from
          || file.status !== current.files[i].status)) {
        throw new Error('The file list changed. Refresh to see the latest files.');
      }
      review = result;
      counted = true;
    });
  }

  function open(file: string, offset = 0) {
    void action('Loading diff…', async () => {
      if (!review) return;
      const { branch, head } = review;
      const result = await app.engine.call('repos.lines', { ...destination, branch, head, path: file, from: offset });
      if ((offset && diff?.fingerprint !== result.fingerprint) || selected.some(f => f.path === file && f.fingerprint !== result.fingerprint)) {
        selected = selected.filter(f => f.path !== file);
        diff = undefined;
        throw new Error('File changed. Review it again.');
      }
      diff = result;
      path = file;
      from = offset;
    });
  }
  function toggle() {
    if (!diff) return;
    selected = chosen ? selected.filter(f => f.path !== path) : [...selected, { path, fingerprint: diff.fingerprint }];
  }
  function commit() {
    void action('Committing…', async () => {
      if (!review || working || !confirm || !message.trim() || !selected.length) return;
      const { branch, head } = review;
      confirm = false;
      committing = true;
      try {
        const r = await app.engine.call('repos.commit', { ...destination, branch, head, files: selected, message: message.trim() });
        app.say('Committed ' + r.commit.short + ' · ' + label);
        message = '';
      } finally {
        committing = false;
      }
      await refresh();
    });
  }
</script>

<div class="review-title">
  <div><h3>{label}</h3><small dir="ltr">{target.path}</small></div>
  {#if !confirm}
    <div class="keys">
      {#if review?.files.length && !counted}
        <button class="lk k" disabled={pending} onclick={showCounts}>Show counts</button>
      {/if}
      <button class="btn out sm k" disabled={pending} onclick={load}>Refresh</button>
    </div>
  {/if}
</div>
{#if error}<p role="alert">{error}</p>{/if}
{#if progress}<p role="status">{progress}</p>{/if}
{#if confirm}
  <p>Commit these whole files in <b>{label}</b>, including unstaged edits. Other staged files stay out. If Git refuses the commit, selected files may remain staged.</p>
  <ul>{#each selected as f}<li>{f.path}</li>{/each}</ul>
  <p>{message}</p>
  <button class="btn out sm k" disabled={pending} onclick={() => confirm = false}>Cancel</button>
  <button class="btn pri k" disabled={pending || working} onclick={commit}>Commit to {label}</button>
{:else}
  {#if review}
    <p>{review.files.length ? 'Open a file to review and select it. Changes include all work in this checkout.' : 'No changes.'}</p>
    {#if review.truncated}<p>Only the first {review.files.length} files are shown.</p>{/if}
    <div class="files">
      {#each review.files.slice(0, visible) as f (f.path)}
        <button class="file-row k" disabled={pending} class:active={diff && path === f.path} onclick={() => open(f.path)}>
          <span dir="ltr">{selected.some(x => x.path === f.path) ? '✓ ' : ''}{f.from ? f.from + ' → ' : ''}{f.path}</span>
          <span class="stats num">{f.status}{#if counted} <span class="add">+{f.add}</span> <span class="del">−{f.del}</span>{/if}</span>
        </button>
      {/each}
      {#if visible < review.files.length}
        <button class="btn out sm k" onclick={() => visible += pageSize}>Show more · {visible} of {review.files.length}</button>
      {/if}
    </div>
    {#if diff}
      <p><b>{path}</b></p>
      {#if diff.total}
        <pre dir="ltr">{#each diff.lines as l}<span class:add={l.kind === 'add'} class:del={l.kind === 'del'}>{l.kind === 'add' ? '+' : l.kind === 'del' ? '-' : ' '}{l.text}{'\n'}</span>{/each}</pre>
        {#if from}<button class="btn out sm k" disabled={pending} onclick={() => open(path, Math.max(0, from - 100))}>Previous</button>{/if}
        {#if from + diff.lines.length < diff.total}<button class="btn out sm k" disabled={pending} onclick={() => open(path, from + diff!.lines.length)}>Next</button>{/if}
      {:else}<p>No text diff available.</p>{/if}
      {#if index?.from}<p>Use the repository’s regular Git tools to commit renames.</p>
      {:else}<button class="btn out sm k" disabled={pending || (!chosen && selected.length >= 100)} onclick={toggle}>{chosen ? 'Remove from commit' : 'Include whole file'}</button>{/if}
    {/if}
    {#if selected.length}
      <label>Commit message<textarea rows="2" class="field" disabled={pending} bind:value={message}></textarea></label>
      <button class="btn pri k" disabled={!message.trim() || pending || working} onclick={() => confirm = true}>Review commit · {selected.length} selected</button>
    {/if}
  {/if}
{/if}

<style>
  h3, p, li { overflow-wrap: anywhere; margin: 8px 0; }
  small,label { display: block; margin: 10px 0; }
  .files { display: grid; gap: 4px; max-height: 20dvh; overflow: auto; }
  .review-title, .file-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; }
  .keys { display: flex; align-items: center; flex-wrap: wrap; justify-content: flex-end; gap: 8px; font-size: 13px; }
  .review-title > div { min-width: 0; }
  h3 { font-weight: 600; margin-block-end: 0; }
  small { color: var(--color-m1); overflow-wrap: anywhere; margin-block-start: 2px; }
  .file-row { padding: 8px 10px; text-align: start; overflow-wrap: anywhere; border-radius: var(--radius-8); }
  .file-row:hover, .file-row.active { background: var(--color-key-soft-hov); }
  .stats { flex: none; color: var(--color-m1); font-size: 12px; }
  .files { margin-block: 10px; }
  pre { border-radius: var(--radius-8); margin-block: 10px; user-select: text; }
  .active { color: var(--color-acc-tx); }
  pre { max-height: 32dvh; overflow: auto; font-size: 12px; background: var(--color-s1); padding: 8px; }
  .add { color: var(--color-green); }
  .del { color: var(--color-red); }
</style>
