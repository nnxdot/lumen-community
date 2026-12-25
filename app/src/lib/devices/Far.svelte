<script lang="ts">
  // A thread on another computer of the set that can't be reached now (SET.md; polish10-computer p4): it stays shown
  // as it was, and this notice in its head says so in words, since when, what can still be done, and a key to
  // Devices, where the address and the reason in full are. Send is off meanwhile (farSend, the composer's `off`).
  import './far.css';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { memberOf } from '../words-set';
  import { WR } from '../words-reach';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const m = $derived(app.machine(s?.machineId));
  const since = $derived(m ? memberOf(app.set, m.id)?.since : undefined);
  const icon = $derived(m?.os === 'linux' ? 'server' : m?.os === 'windows' ? 'monitor' : 'laptop');
  /** On a phone and a Fold the thread's page sits under its bar at a fixed place: the notice's height moves it down
   *  (far.css), measured only when the notice changes size. */
  function room(el: HTMLElement) {
    const host = el.parentElement;
    const ro = new ResizeObserver(() => host?.style.setProperty('--far-h', `${el.offsetHeight}px`));
    ro.observe(el);
    return { destroy: () => (ro.disconnect(), host?.style.removeProperty('--far-h')) };
  }
</script>

{#if m && !m.self && !m.online}
  <div class="far-note" role="status" data-far={m.id} use:room>
    <span class="fic" aria-hidden="true"><Icon name={icon} size={16} /><i></i></span>
    <span class="fw"><b class="bidi">{WR.farTitle(m.name, since, app.minute)}</b><span>{WR.farText}</span></span>
    <button class="btn out k" onclick={() => app.openSettings('devices')}><Icon name="smartphone" size={14} />{WR.farDevices}</button>
  </div>
{/if}
