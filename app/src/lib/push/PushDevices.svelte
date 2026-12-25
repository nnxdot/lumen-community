<script lang="ts">
  // On a computer (docs/PUSH.md): the phones that get a push from this computer when an agent here needs the person.
  // Round 23 (lane alerts; lumen-next-drawings/r23-settings/index.html "notifications"): it moved from Devices to
  // Notifications as "Phones with Lumen closed": each paired phone is a row, those that get pushes with when the last
  // one went, the others with what to turn on, and why none can go (no relay, a relay without push, the hour's
  // limit). The list is push.devices, the push event keeps it current; the phones are the paired devices
  // (remote.get, kept in app.remote).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { Device, PushState } from '../protocol/types';
  import { age } from '../time';
  import { WPU } from '../words-push';
  import { WRA } from '../screens/settings/words-r23s-alerts';
  import './push.css';

  // `devices`: Devices passed its own list before round 23; without it the paired devices the app holds.
  let { devices: given }: { devices?: Device[] } = $props();
  const app = useApp();
  let s = $state.raw<PushState | null>(null);
  const has = $derived(app.has('push'));
  const devices = $derived(given ?? app.remote?.devices ?? []);

  $effect(() => {
    if (!has) return;
    void app.engine
      .call('push.devices', {})
      .then((r) => (s = r))
      .catch(() => {});
    return app.engine.listen((f) => {
      if (f.event === 'push') s = (f.data as { push: PushState }).push;
    });
  });
  const name = (id: string) => devices.find((d) => d.id === id)?.name ?? WRA.removed;
  const problem = $derived(s?.problem && s.problem !== 'no-relay' ? WPU.problem[s.problem] : '');
  // The phones that get pushes first, then the paired phones that haven't turned them on.
  const rows = $derived.by(() => {
    if (!s) return [];
    const on = s.devices.map((d) => ({ id: d.deviceId, name: name(d.deviceId), gets: true, lastAt: d.lastAt }));
    const got = new Set(s.devices.map((d) => d.deviceId));
    const off = devices.filter((d) => (d.os === 'android' || d.os === 'ios') && !got.has(d.id)).map((d) => ({ id: d.id, name: d.name, gets: false, lastAt: undefined }));
    return [...on, ...off];
  });
</script>

{#if has && s}
  <h4 class="hd">{WRA.phonesHead}</h4>
  <div class="card pud dvrows" data-push-devices={s.devices.length}>
    {#each rows as d (d.id)}
      <div class="fl dvrow dev" class:pugets={d.gets}>
        <Icon name="smartphone" size={18} class="dim" />
        <span class="swt dn">
          <b class="ell bidi">{d.gets ? WRA.phoneGets(d.name) : d.name}</b>
          <span>{d.gets ? (d.lastAt ? WRA.lastOne(age(d.lastAt, app.minute), s.relay) : WRA.noneSent) : WRA.phoneOff}</span>
        </span>
      </div>
    {:else}
      <div class="fl dvrow dev"><Icon name="smartphone" size={18} class="dim" /><span class="swt dn"><span>{WRA.noPhones}</span></span></div>
    {/each}
    {#if !s.relay}
      <div class="fl dvrow note pun" role="status"><Icon name="globe" size={18} class="dim" /><span class="swt"><span>{WRA.needsRelay}</span></span></div>
    {:else if problem}
      <div class="fl dvrow note pun" role="status"><Icon name="circle-alert" size={18} class="dim" /><span class="swt"><span>{problem}</span></span></div>
    {/if}
  </div>
{/if}
