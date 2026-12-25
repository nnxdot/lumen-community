<script lang="ts">
  // Round 26 (lane pop, Sam's 23, drawing 9-popups): a dialog's title bar, its title at the left and its own close key
  // (the round Close key, Esc in its tooltip) at the right, on a rule (styles/r12-dialogs.css, `.dialog .dlh`). Put it
  // first in a Bits UI dialog's content in place of its bare title. An alert dialog has no Close of its own, so there
  // the key calls `onClose` (its Cancel).
  import { AlertDialog, Dialog } from 'bits-ui';
  import type { Snippet } from 'svelte';
  import Icon from './Icon.svelte';
  import { WR26P } from '../words-r26-pop';

  let { title, alert = false, onClose, cls = '', actions }: { title: string; actions?: Snippet; alert?: boolean; onClose?: () => void; cls?: string } = $props();
</script>

<div class="dlh {cls}">
  {#if alert}
    <AlertDialog.Title level={2} class="bidi">{title}</AlertDialog.Title>
    <button type="button" class="btn cls k" aria-label={WR26P.close} data-tip="{WR26P.close}|Esc" onclick={onClose}><Icon name="x" size={16} /></button>
  {:else}
    <Dialog.Title level={2} class="bidi">{title}</Dialog.Title>
    {@render actions?.()}
    <Dialog.Close type="button" class="btn cls k" aria-label={WR26P.close} data-tip="{WR26P.close}|Esc" onclick={onClose}><Icon name="x" size={16} /></Dialog.Close>
  {/if}
</div>
