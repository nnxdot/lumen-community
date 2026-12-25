<script lang="ts">
  // A message's attached picture opened large: in the picture viewer (round 9, media/Viewer.svelte), with zoom and
  // what can be done with it. Whatever sets work's `viewing` opens it here; Attached.svelte opens it with the
  // message's other pictures beside it (media/attached.ts).
  import { useApp } from '../state/context';
  import { work } from '../state/work.svelte';
  import { openAttached } from '../media/attached';

  const app = useApp();
  const wk = work(app);
  $effect(() => {
    const a = wk.viewing;
    if (!a) return;
    wk.viewing = null;
    void openAttached(app, [a], a);
  });
</script>
