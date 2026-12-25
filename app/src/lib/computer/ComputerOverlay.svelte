<script lang="ts">
  // r27-computer (item 76, drawing 14 "On the computer"): the page of the shell's two small windows while an agent
  // uses an app (src-tauri/src/computer_ring.rs): `?window=computer-ring`, the ring round the app's window (clicks
  // pass through it), and `?window=computer-pill`, who uses which app and Stop, at the top of the screen. The shell
  // puts who and the app in the address and changes it in place; Stop ends every use on this computer at once.
  import Icon from '../ui/Icon.svelte';
  import { WCU } from './words-r27-computer';
  import './computer.css';

  let { kind }: { kind: 'computer-ring' | 'computer-pill' } = $props();
  const read = () => new URLSearchParams(location.search);
  let q = $state(read());
  let stopping = $state(false);
  const who = $derived(q.get('who') || '');
  const appName = $derived(q.get('app') || '');

  $effect(() => {
    // The window itself is clear: only the ring or the pill draws. The page's ground is also set on the root's own
    // style (static/accent.js), so that is cleared too, and again if a theme change puts it back.
    const root = document.documentElement;
    root.dataset.cuoverlay = '';
    const clear = () => {
      if (root.style.backgroundColor !== 'transparent') root.style.backgroundColor = 'transparent';
    };
    clear();
    const watch = new MutationObserver(clear);
    watch.observe(root, { attributes: true, attributeFilter: ['style'] });
    const again = () => {
      q = read();
      stopping = false;
    };
    addEventListener('popstate', again);
    return () => {
      watch.disconnect();
      removeEventListener('popstate', again);
    };
  });

  async function stopAll() {
    stopping = true;
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      await invoke('computer_stop_all');
    } catch {
      stopping = false;
    }
  }
</script>

{#if kind === 'computer-ring'}
  <div class="curing" aria-hidden="true"></div>
{:else}
  <div class="cupill" role="status">
    <span class="curec" aria-hidden="true"></span>
    <span class="cupw"><b>{who}</b> {WCU.pillUsing(appName)}</span>
    <button type="button" class="cupst" disabled={stopping} aria-label={WCU.stopIt(who, appName)} onclick={stopAll}>
      <Icon name="circle-stop" size={14} />{WCU.stop}
    </button>
  </div>
{/if}
