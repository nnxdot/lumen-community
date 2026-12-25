<script lang="ts">
  // Round 9's one way to show something over Settings: a dialog on a computer (Bits UI's: the focus kept inside, Esc
  // and the scrim close it, the keyboard goes back where it was), a sheet from the bottom on a phone and a Fold (the
  // phone's own sheet: it rises in 400 ms, is dragged down to close with the scrim following, and leaves in 240 ms;
  // Android's Back closes it first). The phone's rows that pick a value, What's New, Licences and Snake use it.
  // r12-settings: inside Settings' pop-up on a computer it is a page in Settings (SetPage.svelte), not a dialog on it.
  import type { Snippet } from 'svelte';
  import { Dialog, Portal } from 'bits-ui';
  import { useApp } from '../../state/context';
  import { leave, scrimIn, sheet as sheetAction } from '../../phone/gesture';
  import Icon from '../../ui/Icon.svelte';
  import { W } from '../../words';
  import { W9 } from './words-r9';
  import { setPagesHere } from './set-pages.svelte';
  import SetPage from './SetPage.svelte';

  let {
    title,
    onClose,
    children,
    wide = false,
    cls = '',
    noKeys = false,
  }: { title: string; onClose: () => void; children: Snippet; wide?: boolean; cls?: string; noKeys?: boolean } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const asPage = !!setPagesHere()?.host && app.layout === 'computer';
  let open = $state(true);
  let scrim: HTMLElement | undefined = $state();
  function close() {
    open = false;
    onClose();
  }
  // The phone's: Android's Back closes the sheet first; round 13: the sheet holds Back itself (phone/back-stack).
  // A sheet goes on the phone's page, or a Fold's right page, so it sits where that page's sheets sit.
  const to = $derived(touch ? (document.querySelector('.fd .half.r') ?? document.querySelector('.ph') ?? 'body') : 'body');
  function onSheetKey(e: KeyboardEvent) {
    if (e.key === 'Escape' && !noKeys) {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  }
</script>

{#if touch}
  <Portal {to}>
    <button class="pscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={close} in:scrimIn|global out:leave|global={{ kind: 'scrim' }}></button>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div class="sheet r9sheet {cls}" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" use:sheetAction={{ onClose: close, scrim: () => scrim }} out:leave|global={{ kind: 'sheet' }} onkeydown={onSheetKey}>
      <span class="grab" aria-hidden="true"></span>
      <h5>{title}</h5>
      <div class="sb scrolls">{@render children()}</div>
    </div>
  </Portal>
{:else if asPage}
  <SetPage {title} cls="r9pg {cls}" onClose={() => { open = false; onClose(); }}>{@render children()}</SetPage>
{:else}
  <Dialog.Root bind:open onOpenChange={(o) => !o && onClose()}>
    <Dialog.Portal>
      <Dialog.Overlay class="scrim r9scrim" />
      <Dialog.Content class="dialog r9dlg {cls}" data-wide={wide || undefined} aria-describedby={undefined}>
        <div class="r9dh">
          <Dialog.Title level={2}>{title}</Dialog.Title>
          <Dialog.Close class="btn cls k" aria-label={W9.close} data-tip="{W9.close}|Esc"><Icon name="x" size={16} /></Dialog.Close>
        </div>
        <div class="r9db">{@render children()}</div>
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>
{/if}
