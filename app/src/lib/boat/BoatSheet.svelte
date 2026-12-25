<script lang="ts">
  // Round 26, lane boat: the sandboxes as a sheet, on a phone (from its row in Machines) and the open Fold (from the
  // list foot's key). The phone's own sheet: it scrolls, and nothing sits under the tab bar or the keyboard.
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import BoatList from './BoatList.svelte';
  import { WB } from '../words-r26-boat';

  let { onClose }: { onClose: () => void } = $props();
</script>

<R9Sheet title={WB.name} {onClose} cls="bt-sheet"><BoatList sheet {onClose} /></R9Sheet>
