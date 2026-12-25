<script module lang="ts">
  import { inTauri } from '../../engine/in-tauri';
  import { invoke } from '../../shell/invoke';

  /** A pane's failure goes to the shell's log, as the page's own errors do (shell.ts). */
  export function noteFailed(error: unknown) {
    const line = `a pane failed: ${String((error as Error)?.stack ?? error)}`;
    if (inTauri()) void invoke('ui_log', { line: line.slice(0, 2000) }).catch(() => {});
  }
</script>

<script lang="ts">
  // Round 13 (Sam's 17): one pane of Side by Side that could not be drawn, or whose thread never came from the engine,
  // says so in its own place, with Close (and Show it alone on a computer); the other panes and the app go on.
  import Icon from '../../ui/Icon.svelte';
  import { WSD } from './words-side';

  let { onClose, onAlone }: { onClose: () => void; onAlone?: () => void } = $props();
</script>

<div class="sbfail" role="alert">
  <Icon name="circle-alert" size={18} />
  <b>{WSD.paneFailed}</b>
  <span>{WSD.paneFailedText}</span>
  <div class="sbfk">
    <button class="btn out k" onclick={onClose}>{WSD.close}</button>
    {#if onAlone}<button class="btn out k" onclick={onAlone}>{WSD.openAlone}</button>{/if}
  </div>
</div>
