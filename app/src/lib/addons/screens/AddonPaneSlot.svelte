<script lang="ts">
  // Round 19, lane addons-screens (ADDONS.md §3.1 pane, §8): an add-on's pane beside the thread on a computer, in the
  // frame Lumen draws for every side pane (Files' and GitHub's: a 46 px bar with the pane's icon, its title and a Close
  // key, the quiet ground, the 1 px rule). One pane beside a thread at a time: opened, it hides Preview, Files, a side
  // chat and GitHub's pane; any of them opened after closes it. Nothing of it loads until one is opened.
  import { untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import { previewShown, showPreview } from '../../preview/pane.svelte';
  import { filesShown, showFiles } from '../../screens/files/open.svelte';
  import { sidePane } from '../../screens/side/pane.svelte';
  import { closeGhPane, ghPaneShown } from '../../screens/git/gh-links.svelte';
  import { closeAddonPane, openAddonPane, paneBeside } from './panes.svelte';
  import { addonOf, addons } from './live.svelte';
  import Pane from './Pane.svelte';

  let { id }: { id: string } = $props();
  const app = useApp();
  const at = $derived(app.layout === 'computer' ? paneBeside(id) : undefined);
  const others = $derived(previewShown(id) || filesShown(id) || sidePane.owner === id || ghPaneShown(id));
  let wasOn = false;
  $effect(() => {
    const g = !!at,
      o = others;
    untrack(() => {
      if (g && o) {
        if (!wasOn) {
          if (previewShown(id)) showPreview(id, false);
          if (filesShown(id)) showFiles(id, false);
          if (sidePane.owner === id) sidePane.owner = sidePane.side = null;
          if (ghPaneShown(id)) closeGhPane(id);
        } else closeAddonPane(id);
        return;
      }
      wasOn = g;
    });
  });
  const a = $derived.by(() => {
    void addons.v;
    return at ? addonOf(at.addonId) : null;
  });
  // An add-on removed or switched off while its pane is open: the pane goes.
  $effect(() => {
    if (at && addons.v && !a) untrack(() => closeAddonPane(id));
  });
</script>

{#if at && a && !others}
  <Pane mode="pane" addon={a} partId={at.partId} threadId={at.threadId ?? id} onClose={() => closeAddonPane(id)} onPane={(pid) => openAddonPane(app, a.id, pid, id)} />
{/if}
