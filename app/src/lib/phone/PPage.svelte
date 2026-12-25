<script lang="ts">
  // A pushed page on a phone, or the Fold's right page: the selection's conversation, or a ready thread's review.
  // Round 24 (Sam, item 6): whatever waits on her (a command, a file or an address asked for, a plan, a question, a
  // secret, a failure) opens as its thread, from a notification and from the Inbox alike, with what it asks at the end
  // of the conversation and every key it had there (Conversation.svelte); once answered, the way on stands over the
  // message box (PNextPill). There are no pages of their own for them any more. A ready thread opens as its device
  // chose (Settings → Threads → Ready to review; the thread by default), and "Review the changes" opens its review.
  import { useApp } from '../state/context';
  import { ThreadPane, ReviewPane, PhoneThread } from '../state/lazy.svelte';
  import { PReviewL } from './lazy-phone.svelte';

  // asked (round 20, readyview): a ready thread's review asked for by "Review the changes", whatever the device chose.
  let { id, view, fold = false, asked = false }: { id: string; view: 'item' | 'thread' | 'new' | 'devices'; fold?: boolean; asked?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  // Kept after it was answered (App.decisionKind), so the way on stays once the keys are pressed.
  const kind = $derived(app.decisionKind(id));
  const waits = $derived(kind === 'request' || kind === 'question' || kind === 'failure');
  const ready = $derived(kind === 'review' && !!s && !s.done);
  const what = $derived.by(() => {
    if (!s) return 'none';
    if (view !== 'thread' && ready && app.readyOpens(id, asked) !== 'thread') return 'review';
    return 'thread';
  });
  // The conversation and the review share the computer's lazy parts (Markdown, the diff view).
  $effect(() => {
    if (what === 'thread' || what === 'review') void ThreadPane.get();
    if (what === 'thread') void PhoneThread.get();
    if (what === 'review') {
      void ReviewPane.get();
      void PReviewL.get();
    }
  });
</script>

{#if what === 'review'}
  {#if PReviewL.c}<PReviewL.c {id} {fold} />{/if}
{:else if what === 'thread'}
  {#if PhoneThread.c}<PhoneThread.c {id} {fold} asked={waits && view !== 'thread'} decision={ready} />{/if}
{/if}
