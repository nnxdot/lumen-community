<script lang="ts">
  // Round 10 (lane r10-thread): makes the quiet record of a request once it is answered (records.svelte.ts). Draws
  // nothing; it sits beside the conversation so the record is made even while the end is scrolled out of view.
  import { useApp } from '../../state/context';
  import { W } from '../../words';
  import { keep } from './records.svelte';
  import { answersWaiting, waitingRecord } from './outwait';
  import { untrack } from 'svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  // Round 10 (join): while it is mounted, this thread's conversation is on screen; an answer given here shows no toast.
  $effect(() => {
    // The id is kept here: at teardown the thread (and so the prop's source) may already be gone.
    const mine = id;
    app.chat = mine;
    return () => {
      if (app.chat === mine) app.chat = null;
    };
  });
  $effect(() => {
    const a = app.answers.get(id);
    if (a?.kind === 'request' && a.pending?.type === 'request') keep(id, { pd: a.pending, text: a.text, no: a.quiet ?? a.text.startsWith(W.denied), ...(a.scope ? { scope: a.scope } : {}) });
    // A new request in the same thread after one was answered: the answer is kept as its record (above), and the new
    // one is asked, its keys and the message box answering it (app.answers would hold them for the old one).
    const p = app.detail?.id === id ? app.detail.pending[0] : undefined;
    if (a && p && a.pending && p.id !== a.pending.id) untrack(() => app.answers.delete(id));
  });
  // Round 26 (item 11): an answer that waits in the outbox is its receipt line, also on a second visit or after a
  // restart, when no answer of this run made the record (lane composer's outbox, read only).
  $effect(() => {
    const ws = answersWaiting(app.away, id);
    if (!ws.length) return;
    const pending = app.detail?.id === id ? app.detail.pending : [];
    untrack(() => {
      for (const w of ws) keep(id, waitingRecord(w, pending));
    });
  });
</script>
