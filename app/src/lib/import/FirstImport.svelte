<script lang="ts">
  // The first open's one line about other apps (IMPORT.md): when the engine finds another app's threads on its
  // computer that are not in Lumen yet, the guide says so under its steps, with Import them (Settings → Import). Says
  // nothing when there are none, and nothing while it looks.
  import './import.css';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { ImportSource } from '../protocol/types-import';
  import { WI } from './words-import';

  const app = useApp();
  let found = $state.raw<ImportSource[]>([]);
  $effect(() => {
    void app.engine.call('import.sources', {}).then(
      (r) => (found = r.sources.filter((s) => !s.problem && s.threads > s.imported).sort((a, b) => b.threads - b.imported - (a.threads - a.imported))),
      () => {},
    );
  });
  const top = $derived(found[0]);
</script>

{#if top}
  <p class="impfirst" role="note">
    <Icon name="download" size={15} />
    <span>{WI.firstLine(top.app, top.threads - top.imported, found.length - 1)}</span>
    <button class="lk k" onclick={() => app.openSettings('import')}>{WI.firstKey}</button>
  </p>
{/if}
