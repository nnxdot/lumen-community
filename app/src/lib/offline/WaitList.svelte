<script lang="ts">
  // Round 26 (Sam's 33): what waits for a thread's computer, in the order it goes when it is back: each one what it is
  // (a message, an answer, a queue change), its words and Cancel; one that may be there already says so and goes once;
  // one refused or too old says why, with Remove. Held (or right-clicked), a row's menu copies its words, so nothing
  // written is lost. Retry now and Close at its foot. In WaitLine's sheet on a phone and the Fold, and its pop-up on a
  // computer.
  import { ContextMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { Away } from './away.svelte';
  import type { OutEntry } from './outbox.svelte';
  import { WO } from '../words-offline';
  import { WC26 } from '../words-r26-composer';

  let { list, name, onRetry, onClose }: { list: OutEntry[]; name: string; onRetry: () => void; onClose: () => void } = $props();
  const app = useApp();
  const away = $derived(app.away as Away | null);
  const message = (e: OutEntry) => e.method === 'thread.send' || e.method === 'thread.steer';
  /** What it is, in its bold word, and its words after it. */
  function parts(e: OutEntry): { what: string; words: string } {
    if (message(e)) return { what: WC26.message, words: e.text ?? '' };
    if (e.method === 'pending.answer') {
      const seen = e.params.seen as { command?: string; path?: string } | undefined;
      return { what: e.what ?? WO.answer(''), words: e.text ?? seen?.command ?? seen?.path ?? '' };
    }
    return { what: WC26.queueChange, words: e.what ?? WO.queueChange };
  }
  /** Where it stands, when that is more than waiting. */
  const state = (e: OutEntry) => (e.state === 'sending' ? WO.sending : e.state === 'refused' ? (e.why ? `${WO.notSent}: ${e.why}` : WO.notSent) : e.state === 'old' ? WO.tooOld : e.maybe ? WO.maybe(name) : '');
  const copyOf = (e: OutEntry) => e.text ?? (message(e) ? '' : (e.what ?? ''));
  const canCancel = (e: OutEntry) => e.state === 'waiting' && !e.maybe;
  const bad = (e: OutEntry) => e.state === 'refused' || e.state === 'old';
</script>

<div class="owsh">
  <p class="owd">{WC26.inOrder}</p>
  <ol class="owrs">
    {#each list as e, i (e.sid)}
      {@const p = parts(e)}
      {@const st = state(e)}
      <ContextMenu.Root>
        <ContextMenu.Trigger>
          {#snippet child({ props })}
            <li {...props} class="owr" class:bad={bad(e)} data-out={e.state} data-sid={e.sid}>
              <span class="own">{i + 1}</span>
              <span class="owa">
                <span class="owaw ell"><b>{p.what}</b>{#if p.words}{' '}<span class="bidi" class:mono={e.method === 'pending.answer' && !e.text}>{p.words}</span>{/if}</span>
                {#if st}<span class="ows" class:owrap={!!e.why}>{st}</span>{/if}
              </span>
              {#if canCancel(e)}<button class="btn sm out k" onclick={() => away?.outbox.cancel(e.sid)}>{WO.cancel}</button>{:else if bad(e)}<button class="btn sm out k" onclick={() => away?.outbox.remove(e.sid)}>{WO.remove}</button>{/if}
            </li>
          {/snippet}
        </ContextMenu.Trigger>
        <ContextMenu.Portal>
          <ContextMenu.Content class="pop owmenu" collisionPadding={8}>
            {#if copyOf(e)}<ContextMenu.Item class="pi" onSelect={() => app.copy(copyOf(e))}><Icon name="copy" />{WO.copy}</ContextMenu.Item>{/if}
            {#if canCancel(e)}<ContextMenu.Item class="pi" onSelect={() => away?.outbox.cancel(e.sid)}><Icon name="x" />{WO.cancel}</ContextMenu.Item>{/if}
            {#if bad(e)}<ContextMenu.Item class="pi" onSelect={() => away?.outbox.remove(e.sid)}><Icon name="x" />{WO.remove}</ContextMenu.Item>{/if}
          </ContextMenu.Content>
        </ContextMenu.Portal>
      </ContextMenu.Root>
    {/each}
  </ol>
  <div class="owf">
    <button class="btn sm pri k" onclick={onRetry}><Icon name="refresh-cw" size={14} />{WC26.retryNow}</button>
    <span class="sp"></span>
    <button class="btn sm out k" onclick={onClose}>{WC26.close}</button>
  </div>
</div>
