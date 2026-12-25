<script lang="ts">
  // Devices (round 23 settings, r23-settings/index.html "Devices"; lane devices). On a computer, this computer comes
  // first, in one card: its name with Rename and Keep awake while agents work (both moved here from General), "On this
  // network" with its switch and its addresses folded, and how your devices reach it away from home drawn as a route
  // (polish 9, RelayRoute). Then your phones and computers as cards (polish 8, DeviceCards), with Pair a phone and its
  // code in view at their head (polish 10, PairCard); joining another computer's set; guests apart; the requests to join
  // and the set's history. GitHub moved to Account; "Pushes with the app closed" (PushDevices) moved to Notifications.
  // On a phone: the computer it is paired with, and Forget (or Leave the demo).
  import './icons-r5';
  import './r9.css';
  import '../../devices/set.css';
  import '../../devices/r23s-devices.css';
  import type { Component } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Prompt from '../Prompt.svelte';
  import { setReach } from '../../devices/remote';
  import { setSettings } from '../../state/settings';
  import { WS } from '../../words-settings';
  import { WP } from '../../words-phone';
  import { WD23 } from '../../devices/words-r23s-devices';
  import RelayRoute from '../../devices/RelayRoute.svelte';
  import Invite from '../../devices/Invite.svelte';
  import DeviceCards from '../../devices/DeviceCards.svelte';
  import TailscaleRow from '../../devices/TailscaleRow.svelte';

  const app = useApp();
  const r = $derived(app.remote);
  const st = $derived(app.settings);
  const self = $derived(app.machines.find((m) => m.self));
  const name = $derived(st?.machineName ?? self?.name ?? app.machineName);
  const fleetActive = $derived(!app.guest && app.has('machine-inspect'));
  // JOIN.md: the requests to join and the set's history, from their own module, when the engine has them.
  let JoinParts = $state.raw<typeof import('../../devices/join-parts') | null>(null);
  $effect(() => {
    if ((r?.lumenRelay || app.set) && !JoinParts) void import('../../devices/join-parts').then((m) => (JoinParts = m));
  });
  let addrOpen = $state(false);
  let renaming = $state(false);
  async function saveName(v: string | null) {
    renaming = false;
    const t = v?.trim();
    if (t && t !== name) await setSettings(app, { machineName: t }, WS.saved);
  }
</script>

{#if app.client}
  {#if fleetActive}
    {#await import('../../fleet/Machines.svelte') then view}<view.default />{/await}
  {:else if !app.guest}
    {#await import('../../agents-there/UpdatesRow.svelte') then view}<view.default />{/await}
    {#each app.machines as m (m.id)}
      <div class="card fl dv"><span class="ell">{m.name}</span><span class="sp"></span>{m.online ? 'Online' : 'Offline'}</div>
    {/each}
  {/if}
  {#each app.info?.held ?? [] as h}<div class="mheld">{h.part} · {h.file}</div>{/each}
  <h4 class="hd">{app.layout === 'fold' ? 'This device' : WS.thisPhone}</h4>
  <div class="card d23phone">
    <div class="fl dv"><Icon name="smartphone" size={16} class="dim" /><span class="ell">{app.demo ? WS.demoPhone : WS.pairedWith(app.machineName || name || 'this computer')}</span></div>
    <div class="fl end"><span class="sp"></span><button class="lk red k" onclick={() => app.openSheet('forget')}>{app.demo ? WP.leaveDemo : WP.forget}</button></div>
  </div>
{:else if !r}
  {#if fleetActive}
    {#await import('../../fleet/Machines.svelte') then view}<view.default />{/await}
  {/if}
  <div class="emptybox">{WS.noRemote}</div>
{:else}
  <div class="devs dvp d23">
    {#if fleetActive}
      {#await import('../../fleet/Machines.svelte') then view}
        <view.default onRenameSelf={() => (renaming = true)} />
      {/await}
    {/if}
    <DeviceCards computersInFleet={fleetActive}><Invite /></DeviceCards>
    <details class="connection-details" open={!fleetActive}>
      <summary class="k">{fleetActive ? 'Connection & power' : WD23.thisComputer} · {name}</summary>
    <div class="card dvrows d23this">
      {#if !fleetActive}
      <div class="fl dvrow d23name">
        <Icon name="monitor" size={18} class="dim" />
        <span class="swt"><b class="ell bidi">{name}</b><span>{WD23.nameLine}</span></span>
        <span class="dvk"><button class="btn out sm k" onclick={() => (renaming = true)}><Icon name="pencil" size={14} />{WD23.rename}</button></span>
      </div>
      {/if}
      <button class="fl sw k dvrow d23net" role="switch" aria-checked={r.enabled} onclick={() => setReach(app, !r.enabled)}>
        <Icon name="s-wifi" size={18} class={r.enabled ? 'on' : 'dim'} />
        <span class="swt"><b>{WD23.onNetwork}</b><span>{r.enabled ? WD23.onNetworkOn(r.addresses.length) : WD23.onNetworkOff}</span></span>
        <span class="bx" class:on={r.enabled}>{#if r.enabled}<Icon name="check" size={10} />{/if}</span>
      </button>
      <!-- Sam's 78: Windows' question about the network belongs to the switch above, so it sits right under it. -->
      {#if app.os === 'windows'}<div class="fl note dvnote"><Icon name="shield" size={14} class="dim" /><span>{WP.reachWindows}</span></div>{/if}
      {#if r.enabled && r.addresses.length}
        <div class="dvaddr">
          <button class="lk k dvat" aria-expanded={addrOpen} onclick={() => (addrOpen = !addrOpen)}>{WD23.addresses}<Icon name="chevron-down" size={13} /></button>
          {#if addrOpen}<ul class="dval">{#each r.addresses as ad (ad)}<li class="mono">{ad}</li>{/each}</ul>{/if}
        </div>
      {/if}
      <TailscaleRow />
      <RelayRoute {name} />
      {#if app.has('keep-awake') && st}
        <button class="fl sw k dvrow d23awake" role="switch" aria-checked={st.keepAwake !== false} onclick={() => setSettings(app, { keepAwake: st.keepAwake === false })}>
          <Icon name="zap" size={18} class={st.keepAwake !== false ? 'on' : 'dim'} />
          <span class="swt"><b>{WD23.keepAwake}</b><span>{WD23.keepAwakeLine}</span></span>
          <span class="bx" class:on={st.keepAwake !== false}>{#if st.keepAwake !== false}<Icon name="check" size={10} />{/if}</span>
        </button>
      {/if}
    </div>

    </details>

    {#if JoinParts}<JoinParts.JoinRequests />{/if}
    {#if JoinParts}<JoinParts.History />{/if}
  </div>
{/if}

{#if !app.guest && app.has("device-lab")}
  <h4 class="hd">Device testing</h4>
  {#await import("../../fleet/DeviceLab.svelte") then lab}<lab.default />{/await}
{/if}

{#if renaming}
  <Prompt title={WD23.renameTitle} value={name} onDone={saveName} />
{/if}

<style>
  .connection-details { margin-block:16px; }
  .connection-details summary { cursor:pointer; padding:12px 4px; font-weight:550; overflow-wrap:anywhere; }
</style>
