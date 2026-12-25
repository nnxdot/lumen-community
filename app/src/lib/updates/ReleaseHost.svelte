<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { useApp } from '../state/context';
  import { changeChannel, live, refresh, stopLive } from './store.svelte';
  import { ups } from '../state/updates.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import '../screens/settings/r9.css';
  import { r9, whatsNewSeen } from '../screens/settings/r9-state.svelte';
  import { WHATS_NEW_EDITION } from '../screens/settings/words-r9';

  const app = useApp();
  const key = 'lumen.channel.intro';
  let intro = $state(false);
  let pending = $state(false);
  let failure = $state('');
  let offered = false;
  const channel = $derived(!app.client && app.info && app.has('updates') ? ups(app).s?.channel : undefined);

  function close() {
    intro = false;
    try { localStorage.setItem(key, '1'); } catch { /* No storage. */ }
  }

  async function enroll() {
    pending = true;
    try { await changeChannel(app, 'beta'); close(); }
    catch { failure = 'Could not join Beta. Try again in Settings → About.'; }
    finally { pending = false; }
  }

  $effect(() => {
    const selected = channel;
    untrack(() => {
      if (selected && live.device && selected !== live.device.channel) {
        stopLive();
        void refresh('read');
      }
    });
  });
  $effect(() => {
    if (offered || app.status !== 'open' || !app.info || !live.device?.enabled || app.guest || r9.whatsNew) return;
    if (!app.client && !channel) return;
    // A newly paired phone can already see many projects. The enrollment
    // choice belongs to this device and waits for any What's New sheet.
    if (whatsNewSeen() < WHATS_NEW_EDITION && (app.projects.length || app.all.length)) return;
    offered = true;
    try { intro = !localStorage.getItem(key) && live.device.channel === 'stable'; } catch { /* About stays available. */ }
  });

  onMount(() => {
    let gone = false;
    let last = 0;
    const poll = () => {
      if (gone || document.hidden || !live.device?.enabled || live.checking || Date.now() - last < 900_000) return;
      last = Date.now();
      void refresh('auto');
    };
    void refresh('read').then(poll);
    const timer = setInterval(poll, 900_000);
    document.addEventListener('visibilitychange', poll);
    return () => {
      gone = true;
      clearInterval(timer);
      document.removeEventListener('visibilitychange', poll);
      stopLive();
    };
  });
</script>

{#if intro && !r9.whatsNew}
  <R9Sheet title="Updates on this device" onClose={close}>
    <p>Stable is selected. Beta gets earlier changes that may still have problems. Other devices keep their own choice.</p>
    <p class="mt-8">Switch back in Settings → About at any time. Your installed build stays until a newer Stable build arrives.</p>
    {#if app.client}<p class="mt-8">This changes live updates and release notes. Install app builds separately.</p>{/if}
    {#if failure}<p role="alert">{failure}</p>{/if}
    <div class="row wnk flex-wrap">
      <button class="btn out k" disabled={pending} onclick={enroll}>Join Beta</button>
      <button class="btn pri k" disabled={pending} onclick={close}>Keep Stable</button>
    </div>
  </R9Sheet>
{/if}
