<script lang="ts">
  // On an Android phone, in Settings, Notifications (docs/NOTIFY.md, "With the app closed"; PLATFORM-04): Stay
  // connected, which holds the connection to the computer with the app closed under one quiet notice. Round 15 (Sam:
  // "just make 'Stay Connected' required, Android is agressive with the connection otherwise"): always on while paired,
  // with no switch. The card says how it stands, and where Android holds it back (battery use not Unrestricted,
  // notifications off) says so plainly with the key to ask again. Nothing here runs a timer: the state is read when the
  // page opens and when the app comes back.
  import Icon from '../ui/Icon.svelte';
  import { getShell } from '../shell/index';
  import type { StayShell, StayState } from '../shell/types';
  import { WL } from '../words-links';
  import './stay.css';

  let stay = $state.raw<StayShell | null>(null);
  let s = $state.raw<StayState | null>(null);

  async function read() {
    if (!stay) return;
    s = await stay.state().catch(() => s);
  }
  $effect(() => {
    void getShell().then(async (sh) => {
      stay = sh.stay ?? null;
      await read();
    });
    // Back from Android's battery question or its settings: read again.
    const back = () => document.visibilityState === 'visible' && void read();
    document.addEventListener('visibilitychange', back);
    return () => document.removeEventListener('visibilitychange', back);
  });

  const word = $derived(!s ? '' : !s.notices ? WL.stayWord.system : !s.paired ? WL.stayWord.unpaired : s.running ? WL.stayWord.on : WL.stayWord.waiting);
  const line = $derived(!s ? '' : !s.notices ? WL.stayNotices : !s.paired ? WL.stayUnpaired : WL.stayOn);
</script>

{#if stay && s}
  <div class="card pu stc" data-stay={!s.notices ? 'system' : s.paired ? (s.running ? 'on' : 'starting') : 'unpaired'}>
    <div class="fl sw stv">
      <span class="swt"><b>{WL.stayHead}</b><span class="pust">{word}</span><span>{line}</span></span>
    </div>
    {#if !s.notices}
      <div class="stbat">
        <Icon name="bell" size={14} />
        <button class="btn out k" onclick={() => stay?.openNotices()}>{WL.noticesKey}</button>
      </div>
    {/if}
    {#if s.paired}
      {#if s.unrestricted}
        <p class="stbat done"><Icon name="check" size={14} /><span>{WL.batteryDone}</span></p>
      {:else}
        <div class="stbat">
          <Icon name="zap" size={14} />
          <span>{WL.battery}</span>
          <button class="btn out k" onclick={() => stay?.openBattery()}>{WL.batteryKey}</button>
        </div>
      {/if}
    {/if}
  </div>
  <p class="snote out">{WL.relayNote}</p>
{/if}
