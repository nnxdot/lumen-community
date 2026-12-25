<script lang="ts">
  // Stash the changes (PANELS-14): what they are, an optional message, then Stash.
  import { useApp } from '../../state/context';
  import Ask from '../Ask.svelte';
  import { repoOf } from './repo.svelte';
  import { WG } from './words-git';

  let { dirty, onDone }: { dirty: number; onDone: () => void } = $props();
  const app = useApp();
  const r = repoOf(app);
  let message = $state('');
  let error = $state<{ lead: string; text: string } | null>(null);
  let busy = $state(false);
  async function yes() {
    busy = true;
    error = null;
    try {
      const x = await app.engine.call('git.stash', { ...r.place, action: 'push', ...(message.trim() ? { message: message.trim() } : {}) });
      r.stashes = x.stashes;
      app.say(WG.stashed);
      void r.load('branches', true);
      onDone();
    } catch (e) {
      error = { lead: WG.notDone, text: (e as Error)?.message || String(e) };
    } finally {
      busy = false;
    }
  }
</script>

<Ask title={WG.stashTitle} text={WG.stashText(Math.max(1, dirty))} yes={WG.stashKey} {busy} {error} onYes={yes} {onDone}>
  <label class="gfield"><span>{WG.stashMessage}</span><input class="field" bind:value={message} autocomplete="off" /></label>
</Ask>
