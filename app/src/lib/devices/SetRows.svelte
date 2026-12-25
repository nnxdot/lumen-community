<script lang="ts">
  // The set (SET.md) on the Devices screen: this computer, the others with how each is reached (in words, with why
  // and since when it can't be), her phones and tablets with whether they are connected here, each with Remove
  // (removed everywhere); joins that wait; guests apart; joining another computer's set; a guest's code.
  import './set.css';
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import type { SetMember } from '../protocol/types';
  import { age } from '../time';
  import { W, dot } from '../words';
  import { WP } from '../words-phone';
  import { pqLine } from './pq';
  import { WSET } from '../words-set';
  import { WSETD } from './words-set-devices';
  import { steady, wasUp } from './steady.svelte';
  import { WH26 } from '../words-r26-head';
  import { WR } from '../words-settings-r5';
  import { answerAsk, joinSet, removeMember } from './set';

  const app = useApp();
  const s = $derived(app.set);
  const computers = $derived(s ? s.members.filter((m) => m.kind === 'computer') : []);
  const phones = $derived(s ? s.members.filter((m) => m.kind === 'device') : []);
  const others = $derived(computers.filter((m) => !m.self).length);
  const name = (id: string) => s?.members.find((m) => m.id === id)?.name ?? '';
  const icon = (m: SetMember) => (m.kind === 'device' ? 'smartphone' : m.os === 'linux' ? 'server' : m.self ? 'monitor' : 'laptop');
  function line(m: SetMember): string {
    if (m.kind === 'device') {
      const seen = m.online ? WSETD.connectedHere : st(m) === 'reconnecting' ? WH26.reconnecting : m.lastSeenAt ? WP.lastSeen(age(m.lastSeenAt, app.minute)) : WSETD.notConnected;
      return dot(seen, m.os ? WP.osName(m.os) : undefined, m.addedBy !== m.id ? WSETD.addedBy(name(m.addedBy)) : undefined);
    }
    const s = st(m);
    if (s === 'reconnecting') return dot(wasUp(m.id) ? WH26.reconnecting : WSET.link.connecting, m.os ? WP.osName(m.os) : undefined);
    const how = m.self ? '' : m.link ? WSET.link[m.link] : '';
    return dot(m.link === 'unreachable' && m.since ? `${how} ${WSET.since(m.since)}` : how, m.os ? WP.osName(m.os) : undefined);
  }
  // Round 26 (item 48): one steady state while it is tried again (steady.svelte.ts), not each try's.
  const st = (m: SetMember) => {
    const trying = m.link === 'connecting' || m.link === 'unreachable';
    return m.self ? 'up' : steady(m.id, m.online && !trying, trying, m.link === 'unreachable' ? m.since : undefined);
  };
  const off = (m: SetMember) => st(m) === 'off';

  let link = $state('');
  let busy = $state(false);
  async function join(e: SubmitEvent) {
    e.preventDefault();
    if (!link.trim() || busy) return;
    busy = true;
    if (await joinSet(app, link)) link = '';
    busy = false;
  }

  let there = $state<{ machineId: string; name: string } | null>(null);
  // The folder browser comes when first asked for: it is not in the Devices screen's own code.
  let AddThere = $state<typeof import('../projects/FolderPick.svelte').default | null>(null);
  async function addThere(machineId: string, name: string) {
    try {
      AddThere ??= (await import('../projects/FolderPick.svelte')).default;
      there = { machineId, name };
    } catch (e) {
      app.fail(e);
    }
  }
  let removing = $state<SetMember | null>(null);
  let removeOpen = $state(false);
  function askRemove(m: SetMember) {
    removing = m;
    removeOpen = true;
  }
</script>

{#if s}
  <!-- Round 7: the rows of Settings' Devices (p6's cards.css): an icon, the name over its line, the keys at the right. -->
  <h4 class="hd">{WSETD.title}</h4>
  <p class="snote out">{WSETD.text}</p>
  <div class="card set dvrows" data-set="members">
    <div class="sgh">{WSETD.computers}</div>
    {#each computers as m (m.id)}
      <div class="fl dvrow dev" data-member={m.id} data-link={m.link}>
        <Icon name={icon(m)} size={18} class="dim" />
        <span class="swt dn">
          <b class="ell bidi">{m.name}{#if m.self}<span class="me">&nbsp;· {WSETD.thisOne}</span>{/if}</b>
          <span class="ell"><span class="dot" class:off={off(m)} class:wait={st(m) === 'reconnecting'}></span>{line(m)}</span>
          {#if m.link === 'unreachable' && m.why && st(m) === 'off'}<span class="why">{m.why}</span>{/if}
          {#if !m.self && pqLine(m, 'computer', app.has('pq'))}{@const q = pqLine(m, 'computer', app.has('pq'))!}<span class="ell pq" class:warn={q.warn} data-pq={m.pq ?? ''}>{q.text}</span>{/if}
        </span>
        <span class="dvk">
          {#if !m.self && m.online && m.machine}
            {@const machine = m.machine}
            <button class="lk k" onclick={() => addThere(machine, m.name)}>{WSETD.addThere}</button>
          {/if}
          {#if m.self ? others > 0 : true}
            <button class="lk red k" onclick={() => askRemove(m)}>{m.self ? WSETD.removeSelf : WSETD.remove}</button>
          {/if}
        </span>
      </div>
    {/each}
    <div class="sgh">{WSETD.devices}</div>
    {#each phones as m (m.id)}
      <div class="fl dvrow dev" data-member={m.id}>
        <Icon name={icon(m)} size={18} class="dim" />
        <span class="swt dn">
          <b class="ell bidi">{m.name}</b>
          <span class="ell"><span class="dot" class:off={off(m)}></span>{line(m)}</span>
          {#if pqLine(m, 'device', app.has('pq'))}{@const q = pqLine(m, 'device', app.has('pq'))!}<span class="ell pq" class:warn={q.warn} data-pq={m.pq ?? ''}>{q.text}</span>{/if}
        </span>
        <span class="dvk"><button class="lk red k" onclick={() => askRemove(m)}>{WSETD.remove}</button></span>
      </div>
    {:else}
      <!-- The page's own words for no paired phone (p6's), as it says them without a set. -->
      <div class="fl dvrow dev empty"><Icon name="smartphone" size={18} class="dim" /><span class="swt"><b>{WR.noDevice}</b><span>{WR.noDeviceText}</span></span></div>
    {/each}
  </div>

  {#if s.asks?.length}
    <h4 class="hd">{WSETD.asks}</h4>
    <div class="card set dvrows">
      {#each s.asks as a (a.id)}
        <div class="fl dvrow dev">
          <Icon name={a.kind === 'device' ? 'smartphone' : 'laptop'} size={18} class="dim" />
          <span class="swt dn"><b class="ell bidi">{a.name}</b><span class="ell">{WSETD.askWords(a.words)}</span></span>
          <span class="dvk">
            <button class="lk k" onclick={() => answerAsk(app, a.id, false)}>{WSETD.deny}</button>
            <button class="btn pri sm k" onclick={() => answerAsk(app, a.id, true)}>{WSETD.allow}</button>
          </span>
        </div>
      {/each}
    </div>
  {/if}

  <h4 class="hd">{WSETD.join}</h4>
  <div class="card set dvrows">
    {#if others > 0}
      <div class="fl dvrow"><span class="swt"><span>{WSETD.inSetAlready}</span></span></div>
    {:else}
      <div class="jn">
        <p class="rlt">{WSETD.joinText}</p>
        <form class="rlf" onsubmit={join}>
          <input class="field" aria-label={WSETD.joinLabel} placeholder={WSETD.joinPlaceholder} spellcheck="false" autocomplete="off" autocapitalize="off" bind:value={link} />
          <button class="btn out k" type="submit" disabled={!link.trim() || busy}>{busy ? WSETD.joining : WSETD.joinGo}</button>
        </form>
        {#if s.joining?.state === 'trying' && s.joining.message}
          <div class="fl rls" role="status"><span class="dot wait"></span><span>{WSETD.asking(s.joining.message)}</span></div>
        {/if}
        {#if s.joining?.state === 'failed' && s.joining.message}
          <div class="fl rls" role="status"><span class="dot off"></span><span>{WSETD.joinFailed(s.joining.message)}</span></div>
        {/if}
      </div>
    {/if}
  </div>

  <h4 class="hd">{WSETD.guests}</h4>
  <p class="snote out">{WSETD.guestsText}</p>
  <div class="card set dvrows">
    {#each s.guests as g (g.id)}
      <div class="fl dvrow dev" data-guest={g.id}>
        <Icon name="smartphone" size={18} class="dim" />
        <span class="swt dn">
          <b class="ell bidi">{g.name}</b>
          <span class="ell"><span class="dot" class:off={!g.online}></span>{dot(g.online ? WP.connectedNow : WP.neverSeen, WP.osName(g.os), WP.pairedAgo(age(g.pairedAt, app.minute)))}</span>
          {#if pqLine(g, 'device', app.has('pq'))}{@const q = pqLine(g, 'device', app.has('pq'))!}<span class="ell pq" class:warn={q.warn} data-pq={g.pq ?? ''}>{q.text}</span>{/if}
        </span>
        <span class="dvk"><button class="lk red k" onclick={() => askRemove({ id: g.id, kind: 'device', name: g.name, addedAt: g.pairedAt, addedBy: '', online: g.online })}>{WSETD.remove}</button></span>
      </div>
    {:else}
      <div class="fl dvrow dev empty"><Icon name="smartphone" size={18} class="dim" /><span class="swt"><span>{WSETD.noGuests}</span></span></div>
    {/each}
    {#if s.guestCode && app.remote?.pairing}
      <div class="fl dvrow note"><Icon name="shield" size={18} class="dim" /><span class="swt"><span>{WSETD.guestCodeOn}</span></span></div>
    {:else}
      <div class="fl dvrow end"><span class="sp"></span><button class="btn out sm k" onclick={() => app.showDevices()}>Manage guests</button></div>
    {/if}
  </div>
{/if}

{#if there && AddThere}<AddThere machineId={there.machineId} name={there.name} onDone={() => (there = null)} />{/if}

<SetAsk bind:open={removeOpen} title={removing?.self ? WSETD.removeSelfAsk : WSETD.removeAsk(removing?.name ?? '')} text={removing?.self ? WSETD.removeSelfText : WSETD.removeText} yes={removing?.self ? WSETD.removeSelf : WSETD.remove} kind="danger" onYes={() => { const m = removing; removeOpen = false; if (m) void removeMember(app, m.id, m.name); }} />
