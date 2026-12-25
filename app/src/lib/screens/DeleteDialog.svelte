<script lang="ts">
  import { AlertDialog } from 'bits-ui';
  import DialogHead from '../ui/DialogHead.svelte';
  import { W } from '../words';

  let { onDone }: { onDone: (yes: boolean) => void } = $props();
  let open = $state(true);
  function done(yes: boolean) {
    open = false;
    onDone(yes);
  }
</script>

<AlertDialog.Root bind:open onOpenChange={(o) => !o && onDone(false)}>
  <AlertDialog.Portal>
    <AlertDialog.Overlay class="scrim" />
    <AlertDialog.Content class="dialog">
      <DialogHead alert title={W.deleteAsk} onClose={() => done(false)} />
      <AlertDialog.Description>{W.deleteText}</AlertDialog.Description>
      <div class="row">
        <AlertDialog.Cancel class="btn out k" onclick={() => done(false)}>{W.cancel}</AlertDialog.Cancel>
        <AlertDialog.Action class="btn danger k" onclick={() => done(true)}>{W.delete}</AlertDialog.Action>
      </div>
    </AlertDialog.Content>
  </AlertDialog.Portal>
</AlertDialog.Root>
