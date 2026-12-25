<script lang="ts">
  // REMOTE.md "The line under it" (round 9, THREAD-42): one that waits in the outbox, where it will be in the thread
  // (a message as her own words; a queue change or an answer as one line), with one line under it in the way of a
  // queued message's (screens/Queued.svelte): what became of it, and Cancel, Copy or Remove. A message that may have
  // arrived is never called unsent, and is never offered to send again: its words are there to copy.
  // Round 26 (Sam's 33, drawing r26-notes/3-phone-offline.html): only a message is drawn here, as her words with one
  // quiet line under it (a clock and whom it waits for, Cancel, or Remove once refused); held or right-clicked, its
  // menu copies the words. An answer and a queue change are no longer drawn in the conversation as dashed messages:
  // the answer's own line is where the request was (lane thread's receipt line), and everything that waits is counted
  // in one line above the message box, with the list in its sheet (WaitLine, WaitList).
  import { splitReply } from '../state/inline-reply';
  import InlineQuote from '../screens/thread/InlineQuote.svelte';
  import { ContextMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { Away } from './away.svelte';
  import type { OutWaiting } from '../state/app.svelte';
  import { WO } from '../words-offline';

  let { w }: { w: OutWaiting } = $props();
  const app = useApp();
  const away = $derived(app.away as Away | null);
  const name = $derived(away?.nameOf(w.machineId) ?? '');
  const parsed = $derived(splitReply(w.text ?? ''));
  const message = $derived(w.method === 'thread.send' || w.method === 'thread.steer');
  const bad = $derived(w.state === 'refused' || w.state === 'old');
  const line = $derived(
    w.state === 'sending'
      ? { icon: 'send', words: WO.sending }
      : w.state === 'refused'
        ? { icon: 'circle-alert', words: WO.notSent }
        : w.state === 'old'
          ? { icon: 'circle-alert', words: WO.tooOld }
          : w.maybe
            ? { icon: 'clock', words: WO.maybe(name) }
            : { icon: 'clock', words: WO.waitsFor(name) },
  );
  const canCancel = $derived(w.state === 'waiting' && !w.maybe);
</script>

{#if message}
  <ContextMenu.Root>
    <ContextMenu.Trigger>
      {#snippet child({ props })}
        <div {...props} class="msg me q ow" class:bad data-out={w.state} data-sid={w.sid}>
          <div class="bub bidi">{#if parsed.reply}<InlineQuote reply={parsed.reply} threadId={w.threadId} />{/if}{parsed.text}</div>
          {#if w.state === 'refused' && w.why}<div class="owhy" role="status">{w.why}</div>{/if}
          <div class="qline">
            <span class="qw" class:ell={!w.maybe} class:owrap={w.maybe} data-tip={w.maybe && w.state === 'waiting' ? WO.maybeTip(name) : undefined}><Icon name={line.icon} size={14} />{line.words}</span>
            {#if canCancel}<button class="qnow k" onclick={() => away?.outbox.cancel(w.sid)}><Icon name="x" size={14} />{WO.cancel}</button>{/if}
            {#if bad}<button class="qnow k oq" onclick={() => away?.outbox.remove(w.sid)}><Icon name="x" size={14} />{WO.remove}</button>{/if}
          </div>
        </div>
      {/snippet}
    </ContextMenu.Trigger>
    <ContextMenu.Portal>
      <ContextMenu.Content class="pop owmenu" collisionPadding={8}>
        {#if w.text}<ContextMenu.Item class="pi" onSelect={() => app.copy(w.text ?? '')}><Icon name="copy" />{WO.copy}</ContextMenu.Item>{/if}
        {#if canCancel}<ContextMenu.Item class="pi" onSelect={() => away?.outbox.cancel(w.sid)}><Icon name="x" />{WO.cancel}</ContextMenu.Item>{/if}
      </ContextMenu.Content>
    </ContextMenu.Portal>
  </ContextMenu.Root>
{/if}
