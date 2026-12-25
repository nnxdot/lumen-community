<script lang="ts">
  // r17-terms: the one-time note before an agent's first run on this computer: its company may record and review what
  // is sent (with its own settings to change that). Send goes on; Not now keeps the message where it was.
  import { Dialog } from 'bits-ui';
  import DialogHead from '../ui/DialogHead.svelte';
  import { WT } from './words-terms';
  import './terms.css';

  let { agent, company, onDone }: { agent: string; company: string; onDone: (go: boolean) => void } = $props();
  let open = $state(true);
  let said = false;
  function done(go: boolean) {
    if (said) return;
    said = true;
    open = false;
    onDone(go);
  }
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && done(false)}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog tdn" data-data-notice>
      <DialogHead title={WT.dataHead(agent)} />
      <Dialog.Description class="tdnx">{WT.dataBody(agent, company)}</Dialog.Description>
      <div class="row tdnk">
        <button type="button" class="btn out k" onclick={() => done(false)}>{WT.dataCancel}</button>
        <span class="sp"></span>
        <button type="button" class="btn pri k" onclick={() => done(true)}>{WT.dataOk}</button>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
