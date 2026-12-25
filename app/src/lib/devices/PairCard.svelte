<script lang="ts">
  // Polish 10 (r23-settings/polish.html): Pair a phone with the code in view. Before the press, a blurred stand-in and
  // the three steps, so it is clear what happens; pressing Show the code makes the code (as before: the engine makes
  // one only when asked, `remote.pair.start`) and the real one fades in sharp in its place. The stand-in is a fixed
  // pattern drawn here, never a code: nothing scans from it. While a code waits: how long it lasts, Copy the link,
  // New code and Cancel the code, as today's pairing card had them.
  import { visibleInterval } from '../ui/visible-interval';
  import type { Component } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { W } from '../words';
  import { WR } from '../words-settings-r5';
  import { WP } from '../words-phone';
  import { WJ } from '../words-join';
  import { W9 } from '../screens/settings/words-r9';
  import { guestCode } from './set';
  import { pairCancel, pairStart } from './remote';
  import { WD23 } from './words-r23s-devices';

  const app = useApp();
  const { guest = false }: { guest?: boolean } = $props();
  const pairing = $derived(!!app.remote?.pairing?.guest === guest ? app.remote?.pairing : undefined);
  /** When each code was first shown, by when it runs out (the bar of how long it lasts starts there). Round 26: not by
   *  its link, which is remade when the computer's addresses change. */
  const SEEN = new Map<number, number>();
  let Qr = $state.raw<Component<{ text: string; label: string }> | null>(null);
  $effect(() => {
    if (pairing && !Qr) void import('./Qr.svelte').then((m) => (Qr = m.default));
  });
  let tick = $state(Date.now());
  $effect(() => {
    if (!pairing) return;
    return visibleInterval(() => (tick = Date.now()), 60_000);
  });
  const clock = (t: number) => new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(t);
  const first = $derived(pairing ? (SEEN.get(pairing.expiresAt) ?? (SEEN.set(pairing.expiresAt, Date.now()), Date.now())) : 0);
  // Round 26 (item 19): the link carries the computer's addresses as they were when the code was made. While a code
  // waits the computer is asked again (now and then, and when the network comes back), and it remakes the link when
  // they changed: same code, the addresses of now.
  const waiting = $derived(!!pairing);
  $effect(() => {
    if (!waiting) return;
    const again = () => void app.engine.call('remote.get', {}).then((r) => (app.remote = r), () => {});
    const stopRefresh = visibleInterval(again, 15_000);
    addEventListener('online', again);
    return () => {
      stopRefresh();
      removeEventListener('online', again);
    };
  });
  const minsLeft = $derived(pairing ? Math.max(0, Math.round((pairing.expiresAt - tick) / 60000)) : 0);
  const left = $derived(pairing ? Math.max(0, Math.min(1, (pairing.expiresAt - tick) / Math.max(60_000, pairing.expiresAt - first))) : 0);
  let busy = $state(false);
  async function show() {
    busy = true;
    if (guest && pairing?.guest) {
      await guestCode(app, pairing.threadId !== undefined ? { threadId: pairing.threadId } : { all: true });
    } else if (!guest && !app.remote?.pairing?.guest) await pairStart(app);
    busy = false;
  }
  // A fixed 21-cell pattern with a QR's three corner marks: a picture of "a code goes here", nothing more.
  const N = 21;
  const STANDIN = (() => {
    let d = '';
    const mark = (x: number, y: number) => (d += `M${x} ${y}h7v7h-7zM${x + 1} ${y + 1}v5h5v-5zM${x + 2} ${y + 2}h3v3h-3z`);
    mark(0, 0);
    mark(14, 0);
    mark(0, 14);
    for (let y = 0; y < N; y++)
      for (let x = 0; x < N; x++) {
        const corner = (x < 8 && y < 8) || (x > 12 && y < 8) || (x < 8 && y > 12);
        if (!corner && (x * 7 + y * 13 + x * y) % 5 < 2) d += `M${x} ${y}h1v1h-1z`;
      }
    return d;
  })();
</script>

<div class="card d23pair" class:on={!!pairing} data-pair={pairing ? 'code' : 'standin'}>
  <span class="d23qr">
    <svg class="d23standin" class:gone={!!pairing && !!Qr} viewBox="-1 -1 {N + 2} {N + 2}" aria-hidden="true" shape-rendering="crispEdges"><path d={STANDIN} fill-rule="evenodd" /></svg>
    {#if pairing && Qr}<span class="d23real"><Qr text={pairing.link} label={guest ? 'Guest invitation' : W.pairPhone} /></span>{/if}
  </span>
  <div class="d23pw">
    <b class="d23pt">{guest ? 'Guest code' : WD23.pairHead}</b>
    {#if pairing}
      {#if guest}
        <p>Watch & comment · <strong>{pairing.threadId ? app.shells.get(pairing.threadId)?.title || 'One conversation' : 'All local conversations'}</strong></p>
        <p>Scan in Lumen on the guest’s phone. Remove their access under Guests at any time.</p>
      {:else}
        <p>{W9.pairText}</p>
        <p class="d23own">{WJ.ownDevices}</p>
      {/if}
      <p class="plast" data-tip={W9.lastsTip(clock(pairing.expiresAt))}>
        <span class="codebar" aria-hidden="true"><span class="codefill" style:transform="scaleX({left})"></span></span>
        <span class="num">{W9.worksFor(minsLeft)} · {W9.waiting}</span>
      </p>
      <div class="keys">
        <button class="btn out k" aria-label={guest ? 'Copy guest link' : WP.copyPairLink} onclick={() => app.copy(pairing.link)}><Icon name="copy" size={15} />{WR.copyLink}</button>
        <button class="lk k" disabled={busy} onclick={show}>{guest ? 'New guest code' : WR.newCode}</button>
        <button class="lk k" disabled={busy} onclick={() => pairCancel(app)}>{WR.stopCode}</button>
      </div>
    {:else}
      <ol class="d23steps">{#each WD23.pairSteps as s (s)}<li>{s}</li>{/each}</ol>
      <div class="keys"><button class="btn pri k d23show" disabled={busy} onclick={show}><Icon name="smartphone" size={15} />{WD23.showCode}</button></div>
    {/if}
  </div>
</div>
