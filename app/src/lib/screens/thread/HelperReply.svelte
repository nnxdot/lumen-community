<script lang="ts">
  import { replyText } from '../steps/reply-text';
  import { onDestroy } from 'svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { useApp } from '../../state/context';
  import { sidesOf } from '../side/side.svelte';

  // Mounted only for an expanded reply. Share the helper card's subscription.
  let { thread, entry }: { thread: string; entry: string } = $props();
  const sides = sidesOf(useApp());
  // svelte-ignore state_referenced_locally
  const view = sides.hold(thread);
  onDestroy(() => sides.release(view.id));
  const reply = $derived(view.entries.find(e => e.id === entry));
  const older = $derived(!reply && view.more && !view.olderFailed && view.entries.length < 5000);
  $effect(() => {
    if (view.loaded && older && !view.older && view.entries.length) void view.loadOlder();
  });
</script>

{#if view.error || view.olderFailed}
  <span role="alert">Couldn’t load this reply.</span>
{:else if !view.loaded || older}
  <span role="status">Loading reply…</span>
{:else if reply?.type === 'agent' && reply.text.trim()}
  <Markdown text={replyText(reply.text, reply.state === 'working')} {thread} />
{:else}
  <span role="status">This reply is unavailable.</span>
{/if}
