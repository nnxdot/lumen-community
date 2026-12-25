<script lang="ts">
  // The top of a branch Undo This Turn left: whose turns it keeps (a key to that thread), and that it archives itself
  // a week after the undo and is never deleted. In place of a fork's "Forked from".
  import './undo.css';
  import { useApp } from '../state/context';
  import { WUA } from './words-ask';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const parent = $derived(s?.forkedFrom ? app.shells.get(s.forkedFrom.threadId) : undefined);
  const on = $derived(s?.undoneAt ? new Date(s.undoneAt + 7 * 86_400_000).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) : '');
  function open() {
    const to = s?.forkedFrom?.threadId;
    if (!to) return;
    if (app.phone) app.pushPage(to, 'thread');
    else app.select(to, 'thread');
  }
</script>

<div class="ut-branch">
  <span class="bidi">{WUA.branchNote(parent?.title, on)}</span>
  {#if parent}{' '}<button class="lk k" onclick={open}>{WUA.openThread}</button>{/if}
</div>
