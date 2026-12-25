<script lang="ts">
  import { Dialog } from 'bits-ui';
  import DialogHead from '../../ui/DialogHead.svelte';
  import { useApp } from '../../state/context';
  import { openPrompt, readPrompt } from './prompt-link';
  import { promptOffer } from './prompt-offer.svelte';

  const app = useApp();
  const offer = promptOffer(app);
  const prompt = $derived(offer.link && readPrompt(offer.link));
  function accept() {
    if (app.status !== 'open' || app.creating || app.guest) return;
    openPrompt(app, offer.link);
    offer.link = '';
  }
</script>

{#if prompt && app.status === 'open'}
  <Dialog.Root open onOpenChange={open => { if (!open) offer.link = ''; }}>
    <Dialog.Portal>
      <Dialog.Overlay class="scrim" />
      <Dialog.Content class="dialog ask" aria-describedby={undefined}>
        <DialogHead title="Review shared prompt" />
        {#if app.guest}
          <p>Guests can’t start a thread.</p>
        {:else}
          <p>Opening a new draft keeps your current work. Review the text and settings before sending.</p>
          {#if prompt.repo}<p>Repository · {prompt.repo}</p>{/if}
          {#if prompt.model}<p>Model · {prompt.model}</p>{/if}
          <pre>{prompt.text}</pre>
        {/if}
        <div class="row">
          <button class="btn out k" onclick={() => offer.link = ''}>Cancel</button>
          {#if !app.guest}<button class="btn pri k" disabled={app.creating} onclick={accept}>Open draft</button>{/if}
        </div>
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>
{/if}

<style>
  pre { max-height: 45dvh; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; padding: 10px; background: var(--color-key-soft); border-radius: var(--radius-8); }
  p { overflow-wrap: anywhere; }
</style>
