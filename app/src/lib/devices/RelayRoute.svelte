<script lang="ts">
  // Polish 9 (r23-settings/polish.html): how your devices reach this computer away from home, drawn as a small route:
  // your phone, the relay, this computer, and a lock on the line when it is post-quantum. A broken link shows where it
  // breaks, with the action that fixes it. Under it one row: what the relay does, and the menu that picks the relay
  // (Lumen's, one of your own, none). Every state comes from what the engine already says: `remote.enabled`,
  // `remote.relay` (address, reach, problem), `remote.lumenRelay` (on, ready) and each device's `pq`.
  import { DropdownMenu } from 'bits-ui';
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import { WP } from '../words-phone';
  import { WJ } from '../words-join';
  import { WR } from '../words-settings-r5';
  import { setReach, setRelay } from './remote';
  import { WD23 } from './words-r23s-devices';
  import { WTS } from './words-r24-tailscale';
  import './r24-tailscale.css';

  let { name }: { name: string } = $props();
  const app = useApp();
  const r = $derived(app.remote);
  const lr = $derived(r?.lumenRelay);
  /** Her own relay, when she set one (it comes before Lumen's). */
  const own = $derived(r?.relay && !r.relay.lumen ? r.relay : undefined);
  const lumenInUse = $derived(!!r?.relay?.lumen);
  /** The relay inside a sentence ("Through your relay"). */
  /** r24 merge: no relay, but Tailscale is on here and her devices are told to use it: away from home they come over
   *  Tailscale, so the route works (only the devices on her tailnet). */
  const overTs = $derived(!!r && r.enabled && !r.relay && !!r.tailscale?.on && !!r.tailscale?.use);
  const viaWords = $derived(own ? WD23.ownRelayIn : WD23.lumensRelay);
  const via = $derived(own ? WD23.ownRelay : overTs ? WTS.tailscale : lr ? WD23.lumensRelay : WD23.noRelay);
  /** Where it breaks: 'relay' (phone to relay: no relay at all, signed out), 'computer' (relay to this computer:
   *  listener off, waiting, connecting), or nothing. */
  type Break = { at: 'relay' | 'computer'; why: string; fix?: 'relay' | 'signin' | 'network'; busy?: boolean };
  const broken = $derived.by<Break | null>(() => {
    if (!r) return null;
    if (!r.enabled) return { at: 'computer', why: WD23.brokenOff, fix: 'network' };
    if (!r.relay) {
      if (overTs) return null;
      if (lr?.ready === 'signed-out') return { at: 'relay', why: WD23.brokenSignedOut, fix: 'signin' };
      return { at: 'relay', why: WD23.brokenNone, fix: 'relay' };
    }
    if (r.relay.reach === 'connecting') return { at: 'computer', why: WD23.brokenConnecting, busy: true };
    if (r.relay.reach === 'waiting' || r.relay.reach === 'off') {
      const p = WP.relayProblem[r.relay.problem ?? 'unreachable'] ?? WP.relayProblem.unreachable;
      return { at: 'computer', why: WD23.brokenWaiting(p) };
    }
    return null;
  });
  // Post-quantum on the line: the engine speaks it and no device connected now is on a classic link.
  const pq = $derived(app.has('pq') && !broken && !(r?.devices ?? []).some((d) => d.online && d.pq === false));
  const said = $derived(WD23.routeOf(WD23.yourPhone, via, name, broken ? WD23.routeBreaks(broken.at === 'relay' ? via : name) : WD23.routeWorks));

  let editing = $state(false);
  let text = $state('');
  let field: HTMLInputElement | undefined = $state();
  let asking = $state(false);
  let busy = $state(false);
  function edit() {
    text = own?.address ?? '';
    editing = true;
    requestAnimationFrame(() => field?.focus());
  }
  async function use(e: SubmitEvent) {
    e.preventDefault();
    await setRelay(app, text);
    editing = false;
  }
  async function lumen(on: boolean) {
    busy = true;
    try {
      app.remote = await app.engine.call('remote.lumenRelay', { on });
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
  /** Lumen's relay: her own relay stops (it comes first) and Lumen's is switched on. */
  async function useLumen() {
    if (own) await setRelay(app, '');
    if (lr && !lr.on) await lumen(true);
  }
  async function useNone() {
    if (own) await setRelay(app, '');
    if (lr?.on) await lumen(false);
  }
  async function newAddress() {
    asking = false;
    try {
      app.remote = await app.engine.call('remote.relay.new', {});
      app.say(WJ.newDone);
    } catch (e) {
      app.fail(e);
    }
  }
  const chosen = $derived(own ? 'own' : lumenInUse || (lr?.on && lr.ready === 'yes') ? 'lumen' : 'none');
</script>

{#if r}
  <div class="d23route" data-route={broken ? `broken-${broken.at}` : 'ok'} role="img" aria-label={said}>
    <span class="d23node"><span class="d23tile" aria-hidden="true"><Icon name="smartphone" size={18} /></span><span class="ell">{WD23.yourPhone}</span></span>
    <span class="d23wire" class:broken={broken?.at === 'relay'} aria-hidden="true">{#if broken?.at === 'relay'}<span class="d23cut"><Icon name="x" size={12} /></span>{/if}</span>
    <span class="d23node"><span class="d23tile" class:acc={!broken && (chosen !== 'none' || overTs)} aria-hidden="true"><Icon name={overTs ? 'link' : 's-cloud'} size={18} /></span><span class="ell">{via}</span></span>
    <span class="d23wire" class:broken={broken?.at === 'computer' && !broken.busy} class:wait={broken?.busy} aria-hidden="true">{#if broken?.at === 'computer' && !broken.busy}<span class="d23cut"><Icon name="x" size={12} /></span>{/if}</span>
    <span class="d23node"><span class="d23tile" aria-hidden="true"><Icon name="monitor" size={18} /></span><span class="ell bidi">{name}</span></span>
    {#if pq}<span class="d23pq chip"><Icon name="lock" size={12} />{WD23.pqRoute}</span>{/if}
  </div>
  <div class="fl dvrow d23rrow">
    <span class="swt">
      <b>{WD23.away}</b>
      {#if broken}<span role="status" class="d23why">{broken.why}</span>
        {#if broken && r.relayStage}<span class="d24stage" data-stage={r.relayStage}>{WTS.stage[r.relayStage]}</span>{/if}
        {#if broken && r.reachHint}<span class="d24hint" role="note" data-hint={r.reachHint.kind}>{r.reachHint.kind === 'exit-node' ? WTS.hintExit(r.reachHint.name) : WTS.hintVpn} {#if r.reachHint.kind === 'exit-node'}{WTS.fixExit}{/if}</span>{/if}
      {:else if overTs}<span>{WTS.awayOverTs}</span>
      {:else}<span>{pq ? WD23.routePq(viaWords) : WD23.routeOk(viaWords)}</span>{#if own}<span class="mono ell" data-tip={own.address}>{own.address}</span>{/if}<span class="d23sealed">{WD23.sealed}</span>{/if}
    </span>
    <span class="dvk">
      {#if broken?.fix === 'network'}<button class="btn out sm k" onclick={() => setReach(app, true)}>{WD23.turnOnNetwork}</button>
      {:else if broken?.fix === 'signin'}<button class="btn out sm k" onclick={() => app.openSettings('account')}>{WJ.signInKey}</button>
      {:else if broken?.fix === 'relay' && lr?.ready === 'yes'}<button class="btn out sm k" disabled={busy} onclick={useLumen}>{WD23.turnOnLumens}</button>
      {:else if broken?.fix === 'relay'}<button class="btn out sm k" onclick={edit}>{WR.setRelay}</button>{/if}
      <Menu label={WD23.relayMenu} cls="btn out sm k d23menu" disabled={busy}>
        {#snippet button()}<span class="ell">{chosen === 'own' ? WD23.ownRelay : chosen === 'lumen' ? WD23.lumensRelay : WD23.noRelay}</span><Icon name="chevron-down" size={13} />{/snippet}
        {#if lr?.ready === 'yes'}
          <DropdownMenu.Item class="pi" onSelect={useLumen}><Icon name="s-cloud" size={15} />{WD23.useLumens}{#if chosen === 'lumen'}<Icon name="check" size={14} class="d23tick" />{/if}</DropdownMenu.Item>
        {:else if lr?.ready === 'signed-out'}
          <DropdownMenu.Item class="pi" onSelect={() => app.openSettings('account')}><Icon name="user" size={15} />{WD23.signInForRelay}</DropdownMenu.Item>
        {/if}
        <DropdownMenu.Item class="pi" onSelect={edit}><Icon name="globe" size={15} />{WD23.useOwn}{#if chosen === 'own'}<Icon name="check" size={14} class="d23tick" />{/if}</DropdownMenu.Item>
        <DropdownMenu.Item class="pi" onSelect={useNone}><Icon name="x" size={15} />{WD23.useNone}{#if chosen === 'none'}<Icon name="check" size={14} class="d23tick" />{/if}</DropdownMenu.Item>
        {#if r.relay && lr}
          <DropdownMenu.Separator class="sepr" />
          <DropdownMenu.Item class="pi" onSelect={() => (asking = true)}><Icon name="refresh-cw" size={15} />{WD23.newRelayAddress}</DropdownMenu.Item>
        {/if}
      </Menu>
    </span>
  </div>
  {#if editing}
    <div class="relay rlbox">
      <p class="rlt">{WP.relayText}</p>
      <form class="rlf" onsubmit={use}>
        <input bind:this={field} class="field" aria-label={WP.relayLabel} placeholder={WP.relayPlaceholder} spellcheck="false" autocomplete="off" autocapitalize="off" bind:value={text} />
        <button class="btn pri k" type="submit" disabled={!text.trim() || text.trim() === own?.address}>{WP.relayUse}</button>
        <button class="lk k" type="button" onclick={() => (editing = false)}>{WR.cancel}</button>
      </form>
    </div>
  {/if}
{/if}

<SetAsk bind:open={asking} title={WJ.newAsk} text={WJ.newText} yes={WJ.newYes} kind="pri" onYes={newAddress} />
