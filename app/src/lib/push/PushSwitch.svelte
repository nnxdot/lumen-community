<script lang="ts">
  // On a phone, in Settings, Notifications (docs/PUSH.md): "Notify me when Lumen is closed", with its state in words:
  // on (and whether the computer can reach the phone), off, not set up in this build, or turned off by the system.
  // The switch is the shell's (it keeps the push token beside the pairing); the computer's side is push.get.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { getShell } from '../shell/index';
  import type { PushPhoneState, Shell } from '../shell/types';
  import type { PushMine } from '../protocol/types';
  import { WN } from '../words-notify';
  import { WPU } from '../words-push';
  import './push.css';

  let { allowed }: { allowed: 'granted' | 'denied' | 'unknown' } = $props();
  const app = useApp();
  let shell = $state.raw<Shell | null>(null);
  let ps = $state<PushPhoneState>('none');
  let mine = $state.raw<PushMine | null>(null);
  const engineHas = $derived(app.has('push'));

  $effect(() => {
    void getShell().then(async (sh) => {
      shell = sh;
      ps = (await sh.pushState?.().catch(() => 'none' as const)) ?? 'none';
    });
  });
  $effect(() => {
    if (!engineHas) return;
    void app.engine
      .call('push.get', {})
      .then((r) => (mine = r))
      .catch(() => {});
  });

  const shown = $derived<'on' | 'off' | 'not-built' | 'system-off' | null>(ps === 'none' ? null : allowed === 'denied' && ps !== 'not-built' ? 'system-off' : ps);
  const line = $derived(
    shown === 'not-built'
      ? WPU.notBuilt
      : shown === 'system-off'
        ? WPU.systemOff
        : shown === 'off'
          ? WPU.off
          : !engineHas
            ? WPU.onOldEngine
            : mine && !mine.relay
              ? WPU.onNoRelay
              : WPU.on,
  );
  const on = $derived(shown === 'on');
  const can = $derived(shown === 'on' || shown === 'off');

  async function flip() {
    if (!shell?.setPush || !can) return;
    try {
      ps = await shell.setPush(!on);
      if (engineHas) mine = await app.engine.call('push.get', {}).catch(() => mine);
    } catch (e) {
      app.fail(e);
    }
  }
</script>

<p class="snote out ntnote"><Icon name="smartphone" size={14} />{shown ? WPU.runningNote : WN.phoneNote}</p>
{#if shown}
  <h4 class="hd">{WPU.phoneHead}</h4>
  <div class="card pu">
    <button class="fl sw k" role="switch" aria-checked={on} aria-disabled={!can} data-push={shown} onclick={flip}>
      <span class="bx" class:on>{#if on}<Icon name="check" size={10} />{/if}</span>
      <span class="swt"><b>{WPU.closedSwitch}</b><span class="pust">{WPU.stateWord[shown]}</span><span>{line}</span></span>
    </button>
  </div>
{/if}
