<script lang="ts">
  // A small dialog that asks for one line of text: renaming a thread or a project.
  // r12-settings: inside Settings' pop-up on a computer it is a page in Settings (settings/SetPage.svelte, loaded then).
  import { Dialog } from 'bits-ui';
  import DialogHead from '../ui/DialogHead.svelte';
  import { W } from '../words';
  import { useApp } from '../state/context';
  import { setPagesHere } from './settings/set-pages.svelte';

  let { title, value = '', action = W.rename, mono = false, placeholder, onDone }: { title: string; value?: string; action?: string; mono?: boolean; placeholder?: string; onDone: (v: string | null) => void } = $props();
  // svelte-ignore state_referenced_locally
  let text = $state(value);
  let open = $state(true);
  const asPage = !!setPagesHere()?.host && useApp().layout === 'computer';
  function done(v: string | null) {
    open = false;
    onDone(v);
  }
</script>

{#if asPage}
  {#await import('./settings/SetPage.svelte') then P}
    <P.default {title} cls="spprompt" onClose={() => { if (open) done(null); }}>
      <form onsubmit={(e) => { e.preventDefault(); done(text); }}>
        <input class="field bidi" class:mono bind:value={text} aria-label={title} {placeholder} spellcheck="false" autocomplete="off" style="margin:0 0 14px;width:100%;max-width:480px" />
        <div class="row spkeys">
          <button type="button" class="btn out k" onclick={() => done(null)}>{W.cancel}</button>
          <button type="submit" class="btn pri k">{action}</button>
        </div>
      </form>
    </P.default>
  {/await}
{:else}
<Dialog.Root bind:open onOpenChange={(o) => !o && onDone(null)}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog" aria-describedby={undefined}>
      <form onsubmit={(e) => { e.preventDefault(); done(text); }}>
        <DialogHead {title} />
        <input class="field bidi" class:mono bind:value={text} aria-label={title} {placeholder} spellcheck="false" autocomplete="off" style="margin:8px 0 14px" />
        <div class="row">
          <button type="button" class="btn out k" onclick={() => done(null)}>{W.cancel}</button>
          <button type="submit" class="btn pri k">{action}</button>
        </div>
      </form>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
{/if}
