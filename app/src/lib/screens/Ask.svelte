<script lang="ts">
  // A dialog that says what an action will do before it is done (undo, merge, discard, commit, a pull request),
  // with its own fields in between, and what went wrong in the words the tool used when it failed.
  // r12-settings: inside Settings' pop-up on a computer it is a page in Settings (settings/SetPage.svelte, loaded then).
  import DialogHead from '../ui/DialogHead.svelte';
  import { Dialog } from 'bits-ui';
  import type { Snippet } from 'svelte';
  import { useApp } from '../state/context';
  import { setPagesHere } from './settings/set-pages.svelte';
  import { W } from '../words';
  import { WW } from '../words-work';

  let {
    title,
    text,
    yes,
    danger = false,
    wide = false,
    busy = false,
    disabled = false,
    why,
    error,
    children,
    onYes,
    onDone,
  }: {
    title: string;
    text?: string;
    yes: string;
    danger?: boolean;
    wide?: boolean;
    busy?: boolean;
    disabled?: boolean;
    /** Why the key is off, for its tooltip. */
    why?: string;
    /** What the tool said when it refused: a sentence, then its own text. */
    error?: { lead: string; text: string } | null;
    children?: Snippet;
    onYes: () => unknown;
    onDone: () => void;
  } = $props();
  let open = $state(true);
  const asPage = !!setPagesHere()?.host && useApp().layout === 'computer';
  function close() {
    open = false;
    onDone();
  }
</script>

{#if asPage}
  {#await import('./settings/SetPage.svelte') then P}
    <P.default {title} cls="spask{wide ? ' spwide' : ''}" onClose={() => { if (open) close(); }}>
      <form onsubmit={(e) => { e.preventDefault(); if (!busy && !disabled) void onYes(); }}>
        {#if text}<p class="spaskt">{text}</p>{/if}
        {@render children?.()}
        {#if error}
          <div class="said" role="alert">
            <b>{error.lead}</b>
            <pre class="mono">{error.text}</pre>
          </div>
        {/if}
        <div class="row spkeys">
          <button type="button" class="btn out k" onclick={close}>{error ? WW.close : W.cancel}</button>
          <button type="submit" class="btn {danger ? 'danger' : 'pri'} k" aria-disabled={busy || disabled} aria-busy={busy} data-tip={disabled ? why : undefined}>{yes}</button>
        </div>
      </form>
    </P.default>
  {/await}
{:else}
<Dialog.Root bind:open onOpenChange={(o) => !o && onDone()}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog ask{wide ? ' wide' : ''}" aria-describedby={undefined}>
      <form onsubmit={(e) => { e.preventDefault(); if (!busy && !disabled) void onYes(); }}>
        <DialogHead {title} />
        {#if text}<p>{text}</p>{/if}
        {@render children?.()}
        {#if error}
          <div class="said" role="alert">
            <b>{error.lead}</b>
            <pre class="mono">{error.text}</pre>
          </div>
        {/if}
        <div class="row">
          <button type="button" class="btn out k" onclick={close}>{error ? WW.close : W.cancel}</button>
          <button type="submit" class="btn {danger ? 'danger' : 'pri'} k" aria-disabled={busy || disabled} aria-busy={busy} data-tip={disabled ? why : undefined}>{yes}</button>
        </div>
      </form>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
{/if}
