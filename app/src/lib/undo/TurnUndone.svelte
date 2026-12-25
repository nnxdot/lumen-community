<script lang="ts">
  // The line Undo This Turn leaves where the turn was (the notice `turn-undone`): where the turns are kept, a key to
  // open that branch, and while the files' restore stands, a key that brings the agent's file changes back.
  import './undo.css';
  import type { NoticeEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import { undoRestore } from '../state/work.svelte';
  import { WUN } from '../words-undo';
  import { WUA } from './words-ask';

  let { id, e }: { id: string; e: NoticeEntry } = $props();
  const app = useApp();
  const branch = $derived(e.detail ? app.shells.get(e.detail) : undefined);
  const r = $derived(e.restoreId && app.detail?.id === id ? app.detail.restores.find((x) => x.id === e.restoreId) : undefined);
  function open() {
    if (!e.detail) return;
    if (app.phone) app.pushPage(e.detail, 'thread');
    else app.select(e.detail, 'thread');
  }
</script>

<div class="note">
  <span class="bidi">{WUN.undoneNote(branch?.title)}</span>{' '}
  {#if branch}<button class="lk k" onclick={open}>{WUA.openBranch}</button>{/if}
  {#if r && !r.undone && app.has('checkpoints')}{' · '}<button class="lk k" onclick={() => undoRestore(app, id, r.id)}>{WUA.filesBack}</button>{/if}
</div>
