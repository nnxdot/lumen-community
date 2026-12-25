<script lang="ts">
  // A held engine on a computer (CONNECT-33, PROTOCOL.md "A held engine"): in the sidebar, above Usage, what is held
  // in words, what to do, and the files by name for whoever helps. It stays until the engine starts again unheld.
  import './far.css';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { WR } from '../words-reach';

  const app = useApp();
  const held = $derived(app.info?.held ?? []);
  const name = $derived(app.machines.find((m) => m.self)?.name || W.thisComputer);
</script>

<!-- Two lines in the sidebar, so the Machines list keeps its room; what is held and why, by file, is its tip. -->
<div class="held-line" role="status" data-tip={held.map((h) => `${WR.heldPart[h.part]} ${WR.heldFile(h)}`).join(' · ')}>
  <b><Icon name="circle-alert" size={14} /><span class="bidi ell">{WR.heldTitle(name)}</span></b>
  <span>{WR.heldShort}</span>
</div>
