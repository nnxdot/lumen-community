<script lang="ts">
  // Polish 8 (r23-settings/polish.html) and the Devices pane's list (index.html): your phones and computers as one set
  // of cards, each with its kind, connected or when it was last seen, how (directly or through the relay, where the
  // engine says it: a linked computer's `link`), post-quantum as a small lock (pq.ts), "This device" on this computer
  // and "Gets pushes" where it does (`push.devices`). Each card has its own … menu: Rename (a paired device), Add a
  // project there (a computer of the set that is connected), Remove (asked first). With a set (SET.md) the cards are
  // the set's members; without one, this computer and the devices paired with it. Then joining another computer's
  // set, the joins that wait, and guests apart.
  import { DropdownMenu } from 'bits-ui';
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import Prompt from '../screens/Prompt.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import type { DeviceOs, PushState, SetMember } from '../protocol/types';
  import PeerRoutes from './PeerRoutes.svelte';
  import { WTS } from './words-r24-tailscale';
  import { age } from '../time';
  import { WP } from '../words-phone';
  import { WSETD } from './words-set-devices';
  import { pqLine } from './pq';
  import { removeDevice, renameDevice } from './remote';
  import { answerAsk, joinSet, removeMember } from './set';
  import { WD23 } from './words-r23s-devices';
  import { steady, wasUp } from './steady.svelte';
  import { WH26 } from '../words-r26-head';
  import type { Snippet } from 'svelte';
  import CloudMark from '../cloud/CloudMark.svelte';
  import { keep, providerOf } from '../cloud/cloud.svelte';

  /** What comes between the heading and the cards: the pairing card (polish 10). When computers are already shown in
   *  the Machines dashboard above (`computersInFleet`), only paired phones/devices render here so computers aren't duplicated. */
  let { children, computersInFleet = false }: { children?: Snippet; computersInFleet?: boolean } = $props();
  const app = useApp();
  const r = $derived(app.remote);
  const s = $derived(app.set);
  const self = $derived(app.machines.find((m) => m.self));
  const thisName = $derived(app.settings?.machineName ?? self?.name ?? app.machineName);

  // Which devices get pushes (PUSH.md), read once and kept by the push event, only where the engine pushes.
  let push = $state.raw<PushState | null>(null);
  $effect(() => {
    if (!app.has('push')) return;
    void app.engine.call('push.devices', {}).then((x) => (push = x)).catch(() => {});
    return app.engine.listen((f) => {
      if (f.event === 'push') push = (f.data as { push: PushState }).push;
    });
  });
  const pushes = $derived(new Set((push?.devices ?? []).map((d) => d.deviceId)));

  type Card = {
    id: string;
    kind: 'computer' | 'device';
    name: string;
    os?: DeviceOs;
    self?: boolean;
    state: 'this' | 'connected' | 'connecting' | 'unreachable' | 'seen' | 'never';
    seenAt?: number;
    how?: 'direct' | 'relay';
    why?: string;
    pq?: { text: string; warn: boolean } | null;
    machine?: string;
    /** remove with the set's removal (everywhere) or the paired device's. */
    member: boolean;
    /** r24-tailscale: a computer of the set other than this one, for its route and its routes. */
    peer?: SetMember;
    renamable: boolean;
  };
  const cards = $derived.by<Card[]>(() => {
    if (!r) return [];
    const devs = new Map(r.devices.map((d) => [d.id, d]));
    const out: Card[] = [];
    if (s) {
      for (const m of s.members) {
        const dev = m.kind === 'device';
        // Round 26 (item 48): one steady state while it is tried again (steady.svelte.ts), not each try's.
        const trying = m.link === 'connecting' || m.link === 'unreachable';
        const st = m.self ? 'up' : steady(m.id, m.online && !trying, trying, m.link === 'unreachable' ? m.since : undefined);
        const state: Card['state'] = m.self ? 'this' : st === 'up' ? 'connected' : st === 'reconnecting' ? 'connecting' : m.link === 'unreachable' ? 'unreachable' : m.lastSeenAt ? 'seen' : 'never';
        out.push({
          id: m.id,
          kind: m.kind === 'computer' ? 'computer' : 'device',
          name: m.self ? thisName : m.name,
          os: m.os,
          self: m.self,
          state,
          seenAt: m.lastSeenAt,
          how: m.link === 'direct' || m.link === 'relay' ? m.link : undefined,
          why: state === 'unreachable' ? m.why : undefined,
          pq: m.self ? null : pqLine(m, dev ? 'device' : 'computer', app.has('pq')),
          machine: !m.self && m.online ? m.machine : undefined,
          member: true,
          renamable: dev && devs.has(m.id),
          peer: !dev && !m.self ? m : undefined,
        });
      }
    } else {
      out.push({ id: 'self', kind: 'computer', name: thisName, os: app.os === 'windows' ? 'windows' : app.os === 'linux' ? 'linux' : 'mac', self: true, state: 'this', member: false, renamable: false });
      for (const d of r.devices)
        out.push({
          id: d.id,
          kind: 'device',
          name: d.name,
          os: d.os,
          state: steady(d.id, d.online) === 'off' ? (d.lastSeenAt !== undefined && d.lastSeenAt > d.pairedAt ? 'seen' : 'never') : d.online ? 'connected' : 'connecting',
          seenAt: d.lastSeenAt,
          pq: pqLine(d, 'device', app.has('pq')),
          member: false,
          renamable: true,
        });
    }
    // This device first, then the connected ones, then by when each was last seen. Round 26 (item 48): one being
    // tried again keeps its place among the connected ones (by name there, so a moment's drop moves nothing).
    const rank = (c: Card) => (c.self ? 0 : c.state === 'connected' || (c.state === 'connecting' && wasUp(c.id)) ? 1 : c.state === 'connecting' ? 2 : 3);
    return out.sort((a, b) => rank(a) - rank(b) || (rank(a) === 1 ? a.name.localeCompare(b.name) : (b.seenAt ?? 0) - (a.seenAt ?? 0)));
  });
  const shownCards = $derived(computersInFleet ? cards.filter((c) => c.kind === 'device') : cards);
  const sectionHead = $derived(
    computersInFleet ? (shownCards.length ? `Paired phones · ${shownCards.length}` : 'Paired phones') : WD23.yours(cards.length),
  );
  // Round 27 (Sam's 62): a computer that is one of her cloud servers wears its provider's mark in place of the laptop.
  $effect(() => keep(app));
  const cloudOf = (c: Card) => (c.kind === 'computer' && !c.self ? providerOf(c.id) ?? providerOf(c.machine) : undefined);
  const others = $derived(s ? s.members.filter((m) => m.kind === 'computer' && !m.self).length : 0);
  const icon = (c: Card) => (c.kind === 'device' ? 'smartphone' : c.os === 'linux' ? 'server' : c.self ? 'monitor' : 'laptop');
  const pill = (c: Card) =>
    c.state === 'this' ? WD23.thisDevice : c.state === 'connected' ? WD23.connected : c.state === 'connecting' ? (wasUp(c.id) ? WH26.reconnecting : WD23.connecting) : c.state === 'unreachable' ? WD23.unreachable : c.state === 'seen' && c.seenAt ? WD23.seen(age(c.seenAt, app.minute)) : WD23.neverSeen;
  const tone = (c: Card) => (c.state === 'this' ? 'me' : c.state === 'connected' ? 'ok' : c.state === 'unreachable' ? 'bad' : c.state === 'connecting' ? 'wait' : 'off');
  const keepAwake = $derived(app.has('keep-awake') && app.settings?.keepAwake !== false);

  let renaming = $state<Card | null>(null);
  let removing = $state<Card | null>(null);
  let removeOpen = $state(false);
  function askRemove(c: Card) {
    removing = c;
    removeOpen = true;
  }
  function remove() {
    const c = removing;
    removeOpen = false;
    if (!c) return;
    void (c.member ? removeMember(app, c.id, c.name) : removeDevice(app, c.id));
  }
  let there = $state<{ machineId: string; name: string } | null>(null);
  let AddThere = $state<typeof import('../projects/FolderPick.svelte').default | null>(null);
  async function addThere(machineId: string, name: string) {
    try {
      AddThere ??= (await import('../projects/FolderPick.svelte')).default;
      there = { machineId, name };
    } catch (e) {
      app.fail(e);
    }
  }

  let joinOpen = $state(false);
  let link = $state('');
  let busy = $state(false);
  async function join(e: SubmitEvent) {
    e.preventDefault();
    if (!link.trim() || busy) return;
    busy = true;
    if (await joinSet(app, link)) {
      link = '';
      joinOpen = false;
    }
    busy = false;
  }
</script>

{#if r}
  {@render children?.()}
  {#if s}
    {#if s.guests.length}
    <h4 class="hd">{WD23.guests}</h4>
    <div class="card dvrows d23guests">
      {#each s.guests as g (g.id)}
        {@const q = pqLine(g, 'device', app.has('pq'))}
        <div class="fl dvrow dev" data-guest={g.id}>
          <Icon name="smartphone" size={18} class="dim" />
          <span class="swt dn">
            <b class="ell bidi">{g.name}</b>
            <span class="ell">Watch & comment · {g.threadId ? app.shells.get(g.threadId)?.title || 'One conversation' : 'All conversations'}</span>
            <span class="ell"><span class="dot" class:off={!g.online}></span>{[g.online ? WP.connectedNow : WP.neverSeen, WP.osName(g.os), q?.text].filter(Boolean).join(' · ')}</span>
          </span>
          <span class="dvk"><button class="lk red k" onclick={() => askRemove({ id: g.id, kind: 'device', name: g.name, state: 'never', member: true, renamable: false })}>{WSETD.remove}</button></span>
        </div>
      {/each}
    </div>
    {/if}
  {/if}
  <h4 class="hd">{sectionHead}</h4>
  {#if shownCards.length}
  <div class="d23grid" data-cards={shownCards.length}>
    {#each shownCards as c (c.id)}
      <div class="card d23dev" class:me={c.self} data-member={c.id} data-state={c.state}>
        <div class="d23dh">
          {#if cloudOf(c)}<CloudMark provider={cloudOf(c)!} size={36} radius="var(--radius-10)" cls="d23cloud" />{:else}<span class="d23tile" class:acc={c.self} aria-hidden="true"><Icon name={icon(c)} size={18} /></span>{/if}
          <b class="ell bidi">{c.name}</b>
          <span class="d23pill chip {tone(c)}">{#if tone(c) === 'ok'}<span class="dot"></span>{/if}{pill(c)}</span>
          {#if !c.self || (c.member && others > 0)}
            <Menu label={WD23.more(c.name)} cls="ib k d23more" tip={WD23.more(c.name)}>
              {#snippet button()}<Icon name="ellipsis" size={16} />{/snippet}
              {#if c.renamable}<DropdownMenu.Item class="pi" onSelect={() => (renaming = c)}><Icon name="pencil" size={15} />{WD23.renameDevice}</DropdownMenu.Item>{/if}
              {#if c.machine}{@const machine = c.machine}<DropdownMenu.Item class="pi" onSelect={() => addThere(machine, c.name)}><Icon name="plus" size={15} />{WD23.addThere}</DropdownMenu.Item>{/if}
              {#if c.renamable || c.machine}<DropdownMenu.Separator class="sepr" />{/if}
              <DropdownMenu.Item class="pi red" onSelect={() => askRemove(c)}><Icon name="x" size={15} />{c.self ? WD23.leave : WD23.remove}</DropdownMenu.Item>
            </Menu>
          {/if}
        </div>
        <div class="d23meta">
          {#if c.os}<span>{WP.osName(c.os)}</span>{/if}
          {#if c.peer?.route}<span data-route={c.peer.route.kind}>{WTS.via[c.peer.route.kind]}</span>{:else if c.how}<span>{c.how === 'relay' ? WD23.throughRelay : WD23.sameNetwork}</span>{/if}
          {#if c.self && r.enabled && r.addresses.length}<span>{WD23.nAddresses(r.addresses.length)}</span>{/if}
          {#if c.self && keepAwake}<span>{WD23.keepsAwake}</span>{/if}
          {#if c.pq && !c.pq.warn}<span class="d23lock"><Icon name="lock" size={12} />{WD23.pq}</span>{/if}
          {#if c.pq?.warn}<span class="d23warn">{c.pq.text}</span>{/if}
          {#if pushes.has(c.id)}<span class="d23push"><Icon name="bell" size={12} />{WD23.getsPushes}</span>{/if}
        </div>
        {#if c.why}<p class="d23whyline">{c.why}</p>{/if}
        {#if c.peer && app.has('tailscale')}<PeerRoutes member={c.peer} />{/if}
      </div>
    {/each}
  </div>
  {/if}
  {#if (computersInFleet ? shownCards.length === 0 : cards.length < 2)}
    <p class="snote out d23none">{WD23.noDevicesLine}</p>
  {/if}

  {#if s?.asks?.length}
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

  {#if s}
    <!-- Joining another computer's set: one quiet row under the list that opens to its field. -->
    <div class="card dvrows d23join">
      {#if others > 0}
        <div class="fl dvrow"><span class="swt"><b>{WD23.join.replace('…', '')}</b><span>{WD23.inSet}</span></span></div>
      {:else}
        <button class="fl dvrow k d23jrow" aria-expanded={joinOpen} onclick={() => (joinOpen = !joinOpen)}>
          <Icon name="link" size={18} class="dim" />
          <span class="swt"><b>{WD23.join}</b><span>{WD23.joinLine} <span class="mono">{WD23.joinCmd}</span></span></span>
          <Icon name={joinOpen ? 'chevron-down' : 'chevron-right'} size={14} class="dim" />
        </button>
        {#if joinOpen || s.joining?.state === 'trying' || s.joining?.state === 'failed'}
          <div class="jn">
            <form class="rlf" onsubmit={join}>
              <input class="field" aria-label={WSETD.joinLabel} placeholder={WSETD.joinPlaceholder} spellcheck="false" autocomplete="off" autocapitalize="off" bind:value={link} />
              <button class="btn out k" type="submit" disabled={!link.trim() || busy}>{busy ? WSETD.joining : WSETD.joinGo}</button>
            </form>
            {#if s.joining?.state === 'trying' && s.joining.message}<div class="fl rls" role="status"><span class="dot wait"></span><span>{WSETD.asking(s.joining.message)}</span></div>{/if}
            {#if s.joining?.state === 'failed' && s.joining.message}<div class="fl rls" role="status"><span class="dot off"></span><span>{WSETD.joinFailed(s.joining.message)}</span></div>{/if}
          </div>
        {/if}
      {/if}
    </div>

  {/if}
{/if}

{#if renaming}
  <Prompt title={WP.renameDevice} value={renaming.name} onDone={(v) => { const id = renaming?.id; renaming = null; if (id && v !== null && v.trim()) void renameDevice(app, id, v.trim()); }} />
{/if}
{#if there && AddThere}<AddThere machineId={there.machineId} name={there.name} onDone={() => (there = null)} />{/if}
<SetAsk bind:open={removeOpen} title={removing?.self ? WSETD.removeSelfAsk : removing?.member ? WSETD.removeAsk(removing?.name ?? '') : WP.removeDeviceAsk(removing?.name ?? '')} text={removing?.self ? WSETD.removeSelfText : removing?.member ? WSETD.removeText : WP.removeDeviceText} yes={removing?.self ? WSETD.removeSelf : WSETD.remove} kind="danger" onYes={remove} />
