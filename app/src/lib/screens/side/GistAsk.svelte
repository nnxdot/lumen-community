<script lang="ts">
  // "Share as a secret gist?" (THREAD-31): what a secret gist is, said before anything leaves the computer.
  import { useApp } from '../../state/context';
  import Ask from '../Ask.svelte';
  import { shareGist } from './side.svelte';
  import { sidePane } from './pane.svelte';
  import { WSD } from './words-side';

  let { id }: { id: string } = $props();
  const app = useApp();
  let busy = $state(false);
  async function yes() {
    busy = true;
    await shareGist(app, id);
    busy = false;
    sidePane.gist = null;
  }
</script>

<Ask title={WSD.gistAsk} text={WSD.gistText} yes={busy ? WSD.gistBusy : WSD.gistKey} {busy} onYes={yes} onDone={() => (sidePane.gist = null)} />
