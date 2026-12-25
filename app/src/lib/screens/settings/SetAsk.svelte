<script lang="ts">
  // r12-settings: a question asked inside Settings before an action (Remove, Delete, Restart): a page in Settings'
  // pop-up on a computer (SetPage), and the alert dialog it was anywhere else. Its key row at the foot, Cancel then the
  // action, as every dialog's.
  import { AlertDialog } from 'bits-ui';
  import DialogHead from '../../ui/DialogHead.svelte';
  import { useApp } from '../../state/context';
  import { setPagesHere } from './set-pages.svelte';
  import SetPage from './SetPage.svelte';
  import { W } from '../../words';

  let {
    open = $bindable(false),
    title,
    text,
    yes,
    kind = 'danger',
    cls = '',
    onYes,
  }: { open?: boolean; title: string; text?: string; yes: string; kind?: 'danger' | 'pri'; cls?: string; onYes: () => void } = $props();
  const app = useApp();
  const asPage = !!setPagesHere()?.host && app.layout === 'computer';
</script>

{#if asPage}
  {#if open}
    <SetPage {title} cls="spask {cls}" onClose={() => (open = false)}>
      {#if text}<p class="spaskt">{text}</p>{/if}
      <div class="row spkeys">
        <button type="button" class="btn out k" onclick={() => (open = false)}>{W.cancel}</button>
        <button type="button" class="btn {kind} k" onclick={() => { open = false; onYes(); }}>{yes}</button>
      </div>
    </SetPage>
  {/if}
{:else}
  <AlertDialog.Root bind:open>
    <AlertDialog.Portal>
      <AlertDialog.Overlay class="scrim" />
      <AlertDialog.Content class="dialog {cls}">
        <DialogHead alert {title} onClose={() => (open = false)} />
        {#if text}<AlertDialog.Description>{text}</AlertDialog.Description>{/if}
        <div class="row">
          <AlertDialog.Cancel class="btn out k">{W.cancel}</AlertDialog.Cancel>
          <AlertDialog.Action class="btn {kind} k" onclick={() => { open = false; onYes(); }}>{yes}</AlertDialog.Action>
        </div>
      </AlertDialog.Content>
    </AlertDialog.Portal>
  </AlertDialog.Root>
{/if}
