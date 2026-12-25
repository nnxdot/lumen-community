<script lang="ts">
  // r24-tailscale (TAILSCALE.md): the Tailscale row in this computer's card on Devices. Her switch (links and the set
  // carry this computer's Tailscale routes, on by default), and under it this computer's MagicDNS name and address as
  // the engine read them, or why there are none (Tailscale off here, or not here at all). An exit node in use is said:
  // it is the likely reason the relay fails (RelayRoute says so with the fix).
  import './r24-tailscale.css';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WTS } from './words-r24-tailscale';

  const app = useApp();
  const t = $derived(app.remote?.tailscale);
  const v4 = $derived(t?.addresses.find((a) => !a.includes(':')) ?? t?.addresses[0]);
  const used = $derived(!!t && t.on && t.use);
  const line = $derived(!t ? WTS.tsNone : !t.on ? WTS.tsStopped : !t.use ? WTS.tsUnused : WTS.tsOn(t.name, v4) || WTS.tsAdapter);
  let busy = $state(false);
  async function flip() {
    if (!t) return;
    busy = true;
    try {
      app.remote = await app.engine.call('remote.tailscale', { on: !t.use });
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
</script>

{#if app.has('tailscale') && app.remote?.enabled}
  {#if t && t.on}
    <button class="fl sw k dvrow d24ts" role="switch" aria-checked={t.use} disabled={busy} onclick={flip} data-ts={used ? 'on' : 'off'}>
      <Icon name="link" size={18} class={used ? 'on' : 'dim'} />
      <span class="swt">
        <b>{WTS.tailscale}</b>
        <span class:mono={used} class="ell d24tsl" data-tip={used ? line : undefined}>{line}</span>
        {#if t.exitNode}<span class="d24exit">{WTS.tsExit(t.exitNode.name)}</span>{/if}
      </span>
      <span class="bx" class:on={t.use}>{#if t.use}<Icon name="check" size={10} />{/if}</span>
    </button>
  {:else}
    <div class="fl dvrow d24ts" data-ts={t ? 'stopped' : 'none'}>
      <Icon name="link" size={18} class="dim" />
      <span class="swt"><b>{WTS.tailscale}</b><span class="d24tsl">{line}</span></span>
    </div>
  {/if}
{/if}
