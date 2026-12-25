<script lang="ts">
  import TicketCount from '../screens/TicketCount.svelte';
  // Round 10 (lane r10-list; locked-2026-11-26/locked-dark.png): the foot of the list, 36 px, on every place. At its
  // left the usage: one small mark per agent that reports a limit, its icon and a 22 px bar in the meter's colours, the
  // four nearest their limit when there are more, then "+n"; the marks are one key that opens the usage card over
  // them. Then the update, one small key as it was at the sidebar's foot, here its icon alone (its words in its tip and
  // for a screen reader), so nothing in the foot moves when it comes. At its right the machines key, which says only
  // what is wrong, and Settings.
  import { useApp } from '../state/context';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import Icon from '../ui/Icon.svelte';
  import UpdateSlot from '../screens/UpdateSlot.svelte';
  import HeldSlot from '../devices/HeldSlot.svelte';
  import { agentColour } from '../agent-colour';
  import { W, meterTone } from '../words';
  import { tightest } from '../usage';
  import { MachinesList, UsageCardPop, openPop, pops, closePop } from './lazy.svelte';
  import { WPL } from './words-places';
  import VoiceSlot from '../voice/Slot.svelte';
  import { live as voiceLive } from '../voice/slots.svelte';
  import { usageRows, openUsage, watchTickets } from '../state/usage.svelte';
  import AddonMeters from '../addons/screens/AddonMeters.svelte';
  import { partsHere } from '../addons/screens/live.svelte';
  import { steady } from '../devices/steady.svelte';
  import BoatKey from '../boat/BoatKey.svelte';
  import '../agents-there/foot-r27.css';

  // Round 18, lane polish (Sam: "in Fold / tablet view since controls are at the top for tabs we could easily have
  // usage at the bottom left like on PC"): with `fold` this is the open Fold's and a tablet's list foot
  // (phone/FoldApp.svelte). The usage marks open the usage view as a sheet, as the phone does; the machines key opens
  // the Machines place; Settings stays in the strip above (lane shell), so it is not here twice.
  let { fold = false }: { fold?: boolean } = $props();

  const app = useApp();
  // As the usage card: an agent this computer has, or one whose limits were read; never one with nothing to show
  // (`inUsage`, round 23: no limit, or an API key with no limit read).
  const accounts = $derived(usageRows(app));
  $effect(() => watchTickets(app, true));
  const rows = $derived(
    accounts.visible.map((u) => {
      const t = tightest(u);
      return { id: u.agentId, name: app.agentName(u.agentId), tickets: !app.guest && u.resetTickets?.count, left: t ? t.left : 101, tone: t ? meterTone(t.left) : null };
    }),
  );
  // Four at most: the four nearest their limit. Round 27 (lane updates, Sam's 58 and 63; drawing 3-foot-updates): and
  // only as many as the room the keys at the right leave (the update key, Boat's key, the machines
  // key, Settings), the rest in "+n", so no key is ever drawn over another and Settings always has its place.
  // Round 26 (lane head, item 48): a machine tried again is not counted offline until it is given up (steady.svelte.ts).
  const off = $derived(app.machines.filter((m) => (m.self ? !m.online : steady(m.id, m.online) === 'off')).length);
  const tickets = $derived(app.guest ? 0 : accounts.visible.reduce((sum,u) => sum + (u.resetTickets?.count ?? 0), 0));
  const MARK = 52;
  let footW = $state(0);
  let endW = $state(0);
  let amW = $state(0);
  // Round 29 (Sam's 134, the open Fold's foot: the keys at the right ran past the screen's edge). The sum missed one of
  // the foot's two 8 px gaps (the marks, the spacer, the right group), so Settings could stand up to 8 px past the
  // edge; the Fold's marks key has 4 px more padding. And on the Fold the machines key's words ("1 offline") never gave
  // way: they go once even one mark would not fit beside them (the dot, the tip and its name say it). `mwW` is the
  // words' width as drawn (0 while hidden), `mwKeep` as last drawn, so the right group's own width never depends on
  // whether they show and the choice cannot swing back and forth.
  let mwW = $state(0);
  let mwKeep = $state(0);
  $effect(() => {
    if (mwW) mwKeep = mwW;
  });
  const PAD = $derived(22 + 16 + (fold ? 4 : 0));
  const useW = (n: number) => MARK * n + (amW ? amW + 12 : 0) + (rows.length > n ? 22 : 0);
  // The right group without the machines key's words, and the words with their 7 px gap.
  const endBare = $derived(endW - (off && mwW ? mwW + 7 : 0));
  const mwRoom = $derived(off && mwKeep ? mwKeep + 7 : 0);
  const bare = $derived(fold && !!footW && !!endW && !!mwRoom && footW - PAD - endBare - mwRoom < useW(1));
  const fits = $derived.by(() => {
    if (!footW || !endW) return 4;
    const room = footW - PAD - endBare - (bare ? 0 : mwRoom);
    for (let n = Math.min(4, rows.length); n > 1; n--) if (useW(n) <= room) return n;
    return 1;
  });
  const shown = $derived(rows.length > fits ? [...rows].sort((a, b) => a.left - b.left).slice(0, fits) : rows);
  const words = $derived([
    ...rows.map(r => r.left <= 100 ? `${r.name} ${r.left}% left` : r.tickets ? r.name : `${r.name} ${W.usageUnreadable}`),
    ...(tickets ? [tickets + (tickets === 1 ? ' reset ticket' : ' reset tickets')] : []),
  ].join(', '));

  const mTip = $derived(off ? WPL.offlineTip(off, app.machines.length) : WPL.allReachable);
  let useKey: HTMLButtonElement | undefined = $state();
  let mKey: HTMLButtonElement | undefined = $state();
</script>

{#if !fold}
<HeldSlot />
{#if voiceLive.call}<VoiceSlot part="sidebar" />{/if}
{/if}
<div class="pl-foot ft27" class:pl-ffoot={fold} bind:clientWidth={footW}>
  {#if rows.length || accounts.allHidden || partsHere(app, 'usage').length}
    <button class="pl-use k" bind:this={useKey} class:on={fold ? app.sheet === 'usage' : pops.open === 'usage'} aria-label={words ? WPL.usage + ": " + words : WPL.usage} data-tip={fold || pops.open === 'usage' ? undefined : WPL.usageTip} aria-haspopup="dialog" aria-expanded={fold ? app.sheet === 'usage' : pops.open === 'usage'} onclick={() => (fold ? openUsage(app, useKey) : useKey && openPop('usage', useKey))}>
      {#if accounts.allHidden}<span class="ell">{WPL.usage}</span>{/if}
      {#each shown as u (u.id)}
        <span class="pl-u"><AgentIcon agentId={u.id} size={13} /><i class="pl-bar">{#if u.tone}<b class="mt-{u.tone}" style:background-color={u.tone === "ok" ? agentColour(u.id) : undefined} style:width="100%" style:transform-origin="left" style:transform="scaleX({u.left / 100})"></b>{/if}</i></span>
      {/each}
      <span class="pl-am" bind:clientWidth={amW}>{#if tickets}<TicketCount count={tickets} />{/if}<AddonMeters mode="marks" /></span>
      {#if rows.length > shown.length}<span class="pl-more">{WPL.moreAgents(rows.length - shown.length)}</span>{/if}
    </button>
  {/if}
  <span class="pl-sp"></span>
  <span class="pl-end" bind:clientWidth={endW}>
  {#if fold}
    <span class="pl-upd"><UpdateSlot mode="fold" /></span>
  {:else}
    {#await import('../agents-there/UpdateKey.svelte') then M}<M.default />{/await}
  {/if}
  <BoatKey {fold} />
  {#if app.machines.length}
    <button class="pl-mach k" class:bare class:on={pops.open === 'machines'} bind:this={mKey} aria-label="{WPL.machines}: {mTip}" data-tip={fold || pops.open === 'machines' ? undefined : mTip} aria-haspopup="dialog" aria-expanded={pops.open === 'machines'} onclick={() => mKey && openPop('machines', mKey)}>
      <span class="pl-mi"><Icon name="monitor" size={16} /><em class:warn={off > 0}></em></span>{#if off}<span class="pl-mw" bind:clientWidth={mwW}>{WPL.offline(off)}</span>{/if}
    </button>
  {/if}
  <!-- Round 18: on the Fold and a tablet too, Settings at the foot as on a computer (the strip's key is gone). -->
  <button class="ib k pl-set" aria-label={W.settings} data-tip={fold ? undefined : W.settings} class:on={!!app.settingsTab} aria-current={fold && app.settingsTab ? 'page' : undefined} onclick={() => (fold ? app.openSettings() : app.settingsTab ? app.back() : app.openSettings())}><Icon name="settings" size={fold ? 19 : 16} /></button>
  </span>
</div>
{#if pops.open === 'machines' && MachinesList.c && pops.from}<MachinesList.c anchor={pops.from} onClose={closePop} />{/if}
{#if pops.open === 'usage' && UsageCardPop.c && pops.from}<UsageCardPop.c anchor={pops.from} onClose={closePop} />{/if}
