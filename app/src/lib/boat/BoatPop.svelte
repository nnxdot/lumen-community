<script lang="ts">
  // Round 26, lane boat: the bottom bar key's pop-up on a computer, over the foot as the machines list is. Loaded when
  // first opened (BoatKey.svelte).
  import Pop from '../places/Pop.svelte';
  import BoatList from './BoatList.svelte';
  import { WB } from '../words-r26-boat';

  let { anchor, onClose }: { anchor: HTMLElement; onClose: () => void } = $props();
</script>

<Pop {anchor} label={WB.name} place="above" align="end" width={368} {onClose} cls="bt-pop">
  <BoatList {onClose} />
</Pop>
