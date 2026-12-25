<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // One file of a commit or a pull request, read-only: its head (fold, path, +/−) and, opened, its lines as the
  // review draws them. Read when first opened; at most what the engine sends (3,000 lines), with how many it has.
  import type { DiffLine, FileStatus } from '../../protocol/types';
  import type { FileDiffReply } from '../../protocol/types-github';
  import Icon from '../../ui/Icon.svelte';
  import Path from '../../ui/Path.svelte';
  import CodeLine from '../../code/CodeLine.svelte';
  import FileBadge from '../FileBadge.svelte';
  import { n0 } from '../../words';
  import { WG } from './words-git';

  let { path, from, status, add, del, binary = false, read, notes = [], open = $bindable(false) }: {
    path: string;
    from?: string;
    status?: FileStatus;
    add: number;
    del: number;
    binary?: boolean;
    read: () => Promise<FileDiffReply>;
    notes?: { line?: number; author: string; body: string }[];
    open?: boolean;
  } = $props();
  let lines = $state.raw<DiffLine[] | null>(null);
  let total = $state(0);
  let failed = $state<string | null>(null);
  $effect(() => {
    if (open && !lines && !binary && !failed)
      void read().then(
        (r) => ([lines, total] = [r.lines, r.total]),
        (e) => (failed = (e as Error)?.message || String(e)),
      );
  });
  const sign = (k: DiffLine['kind']) => (k === 'add' ? '+' : k === 'del' ? '−' : '');
</script>

<div class="df gdf" class:open>
  <div class="h">
    <button class="fhd k" aria-expanded={open} onclick={() => (open = !open)}><Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} /><Path {path} /></button>
    {#if status}<FileBadge {status} />{/if}
    <span class="sp"></span>
    {#if add}<span class="ad">+{n0(add)}</span>{/if}
    {#if del}<span class="rm">−{n0(del)}</span>{/if}
    {#if notes.length}<span class="gcm num"><Icon name="message-square" size={13} />{n0(notes.length)}</span>{/if}
  </div>
  {#if open}
    {#if from}<div class="nolines">{from} →</div>{/if}
    {#if binary}
      <div class="nolines">{WG.binary}</div>
    {:else if failed}
      <div class="nolines">{failed}</div>
    {:else if !lines}
      <GitSkeleton label={WG.loading} diff />
    {:else}
      <div class="gdl">
        {#each lines as l, i (i)}
          {#if l.kind === 'hunk'}
            <div class="ln hunk"><span></span><span></span><span class="sg"></span><code>{l.text}</code></div>
          {:else}
            <div class="ln {l.kind}"><span>{l.old !== undefined ? n0(l.old) : ''}</span><span>{l.new !== undefined ? n0(l.new) : ''}</span><span class="sg">{sign(l.kind)}</span><code><CodeLine text={l.text} lang={path} /></code></div>
            {#each notes.filter((n) => n.line !== undefined && n.line === l.new && l.kind !== 'del') as n, j (j)}
              <div class="gnote2"><b>{n.author}</b><span class="bidi">{n.body}</span></div>
            {/each}
          {/if}
        {/each}
        {#if total > lines.length}<div class="nolines">{WG.moreLines(total - lines.length)}</div>{/if}
      </div>
    {/if}
  {/if}
</div>
