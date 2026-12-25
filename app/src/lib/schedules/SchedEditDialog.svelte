<script lang="ts">
  // On a computer: making or changing a schedule in a dialog over Schedules.
  import { Dialog } from 'bits-ui';
  import DialogHead from '../ui/DialogHead.svelte';
  import { useApp } from '../state/context';
  import { WS } from '../words-schedules';
  import SchedEditor from './SchedEditor.svelte';

  const app = useApp();
  const sc = app.schedules;
  const id = $derived(sc.edit?.id);
  let open = $state(true);
</script>

<Dialog.Root bind:open onOpenChange={(o) => !o && (sc.edit = null)}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog ask wide schdlg" aria-describedby={undefined}>
      <DialogHead title={id ? WS.editSchedule : WS.newSchedule} />
      {#key id}<SchedEditor {id} onDone={() => (sc.edit = null)} />{/key}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
