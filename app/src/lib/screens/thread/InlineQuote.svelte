<script lang="ts">
  import type { InlineReply } from '../../state/inline-reply';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';

  let { reply, threadId, remove }: { reply: InlineReply; threadId: string; remove?: () => void } = $props();
  const app = useApp();
  function jump() {
    if (app.detail?.id === threadId) app.detail.composer.revealReply?.(reply);
  }
</script>

<div class="inline-quote" class:composing={!!remove}>
  <button type="button" class="jump k" onclick={jump} aria-label={'Jump to original · ' + reply.author + ' · ' + reply.excerpt}>
    <b class="ell bidi">{reply.author}</b>
    <span class="ell bidi">{reply.excerpt.replace(/ \[attachment [\w-]+\]$/, '')}</span>
  </button>
  {#if remove}
    <button type="button" class="remove k" aria-label="Remove reply" data-tip="Remove reply" onclick={remove}><Icon name="x" size={15} /></button>
  {/if}
</div>

<style>
  .inline-quote {
    display: flex; align-items: stretch; color: var(--color-tx); min-width: 0;
    /* Use a ground checked against tx in every theme. A mixed accent
       can lose contrast and serialize to an unreadable live-check value. */
    background: var(--color-s2);
    border-radius: var(--radius-10);
    margin-block-end: 6px; white-space: normal; font-size: .9em; line-height: 1.35;
    max-width: min(100%, 38em); width: 100%; box-sizing: border-box;
  }
  .inline-quote.composing { max-width: 100%; flex: 1 0 100%; grid-column: 1 / -1; }
  .jump, .remove { background: transparent; border: none; color: inherit; font: inherit; cursor: pointer; }
  .jump {
    position: relative; display: grid; grid-template-columns: minmax(0,1fr); text-align: start;
    padding: 6px 10px; padding-inline-start: 19px; flex: 1; min-width: 0;
  }
  .jump::before {
    content: ''; position: absolute; inset-inline-start: 8px; inset-block: 8px;
    width: 3px; border-radius: var(--radius-4); background: var(--color-acc);
  }
  .jump b { font-weight: 650; }
  .remove { display: grid; place-items: center; flex: none; width: 42px; }
  .jump:hover, .remove:hover { background: color-mix(in srgb, currentColor 6%, transparent); border-radius: var(--radius-10); }
  @media (prefers-reduced-motion: no-preference) {
    :global([data-effects='calm']) .composing { animation: quote-in 150ms ease-out; }
    :global([data-effects='full']) .composing { animation: quote-in 240ms cubic-bezier(.2,.9,.26,1.32); }
  }
  @keyframes quote-in { from { opacity: 0; transform: translateY(5px) scale(.985); } to { opacity: 1; transform: none; } }
</style>
