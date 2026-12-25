<script lang="ts">
  // Settings → Cloud (docs/CLOUD.md): her cloud servers as cards, each with where it stands in words (the provider's
  // own word for its power), its price a month, and a "…" menu: Switch Off (asked first: it is billed while off),
  // Switch On, Delete (what is lost said first), Forget for one that was never made. "New Cloud Server…" is the part's
  // one filled key. Machines labelled as Lumen's with no record here, and the tokens kept, follow.
  import '../tools/tools.css';
  import './icons-cloud';
  import './cloud.css';
  import { DropdownMenu } from 'bits-ui';
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import { type CloudMachine, type CloudOther, type CloudProvider, type CloudServer, type CloudState } from '../protocol/types';
  import { WR26S } from '../words-r26-settings';
  import { agentsWant } from '../agents-there/want.svelte';
  import './cloud-r26.css';
  import { W } from '../words';
  import { money, PROVIDER, WC, WM } from './words-cloud';
  import MineSheet from './MineSheet.svelte';
  import { cloud, follow } from './cloud.svelte';
  import CloudSheet from './CloudSheet.svelte';
  import CloudSteps from './CloudSteps.svelte';
  import CloudMark from './CloudMark.svelte';
  import { Portal } from 'bits-ui';
  import { chipWord, offersRetry, settingUp, tipOf, tipParts, wrong } from './setup-view';
  import './r23s-cloud.css';
  import { WD23 } from '../devices/words-r23s-devices';

  const app = useApp();
  $effect(() => follow(app));
  // A phone's and a Fold's section pills scroll sideways: Cloud's is brought into view when the part opens.
  $effect(() => {
    document.querySelector('.ptabs .on')?.scrollIntoView({ block: 'nearest', inline: 'center' });
  });
  const s = $derived(cloud.s);
  /** The sheet is open (true), or open on one provider to give it a new token. */
  let making = $state<boolean | CloudProvider>(false);
  /** The steps sheet, open on one server (its status pressed). */
  let stepsOf = $state<string | null>(null);
  /** The status that opened it, which has the keyboard back once it closes (SetPage's own return finds the rows
   *  still inert at that moment). */
  let stepsFrom: HTMLElement | null = null;
  function closeSteps() {
    stepsOf = null;
    const k = stepsFrom;
    stepsFrom = null;
    requestAnimationFrame(() => {
      if (k?.isConnected && !k.closest('[inert]')) k.focus({ preventScroll: true });
    });
  }
  /** Round 22: the Set Up sheet, open on one of her machines. */
  let mineOf = $state<CloudMachine | null>(null);
  let refreshing = $state(false);
  async function refresh() {
    refreshing = true;
    try {
      cloud.s = await app.engine.call('cloud.refresh', {});
    } catch (e) {
      app.fail(e);
    } finally {
      setTimeout(() => (refreshing = false), 600);
    }
  }
  /** Her own machines Lumen didn't make, after the servers; one Lumen set up shows once, as its server. */
  const mine = $derived.by<CloudMachine[]>(() => {
    if (!s || s.ready !== 'yes' || !s.providers.some((p) => p.token)) return [];
    const members = new Set(s.servers.map((x) => x.member).filter(Boolean));
    return (s.machines ?? []).filter((m) => !(m.member && members.has(m.member)));
  });
  /** The power switch: off is asked first (it is billed while off); on is asked for a machine of hers, as the menu does. */
  function power(x: CloudServer) {
    if (x.busy || x.power === 'starting' || x.power === 'stopping') return;
    if (x.power === 'off') {
      if (x.existing) ask({ kind: 'on', server: x });
      else void run(() => app.engine.call('cloud.power', { id: x.id, on: true }), WC.switchedOn(x.name));
    } else ask({ kind: 'off', server: x });
  }
  type Asked = { kind: 'on'; server: CloudServer } | { kind: 'off'; server: CloudServer } | { kind: 'delete'; server: CloudServer } | { kind: 'retry'; server: CloudServer } | { kind: 'restart'; server: CloudServer; running: number } | { kind: 'other'; other: CloudOther } | { kind: 'token'; provider: CloudProvider };
  let asked = $state<Asked | null>(null);
  let askOpen = $state(false);

  const ready = $derived(s?.ready === 'yes');
  const hm = (t: number) => new Date(t).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  const shape = (x: CloudServer) => WC.sizeLine(x.size.cpus, x.size.memoryGb);
  const onTheWay = (x: CloudServer) => x.stage === 'asked' || x.stage === 'making' || x.stage === 'setting-up';
  function stateWord(x: CloudServer): string {
    const step = chipWord(x);
    if (step) return step;
    if (x.stage !== 'joined') return WC.stage[x.stage];
    return x.power ? WC.power[x.power] : WC.stage.joined;
  }
  const tone = (x: CloudServer) => (x.stage === 'failed' || x.stage === 'gone' || wrong(x) ? 'bad' : onTheWay(x) || settingUp(x) || x.busy ? 'busy' : x.power === 'off' ? 'off' : 'ok');
  // The status's hover card (the step, how long it has taken, the last line): its own, above the status, wrapped, so
  // it never lies over the card's words as the app's one-line tip did. A mouse after 400 ms, or the keyboard's focus;
  // it reads the time when it opens, and no timer keeps it.
  let hov = $state<{ id: string; left: number; bottom: number; now: number } | null>(null);
  let hovTimer: ReturnType<typeof setTimeout> | undefined;
  const hovServer = $derived(hov ? s?.servers.find((y) => y.id === hov!.id) : undefined);
  const hovParts = $derived(hovServer && hov ? tipParts(hovServer, hov.now) : undefined);
  function hovAt(el: HTMLElement, id: string) {
    const r = el.getBoundingClientRect();
    hov = { id, left: Math.max(8, Math.min(r.left, innerWidth - 428)), bottom: innerHeight - r.top + 6, now: Date.now() };
  }
  function hovIn(e: PointerEvent, id: string) {
    if (e.pointerType !== 'mouse') return;
    const el = e.currentTarget as HTMLElement;
    clearTimeout(hovTimer);
    hovTimer = setTimeout(() => hovAt(el, id), hov ? 0 : 400);
  }
  function hovOut() {
    clearTimeout(hovTimer);
    hov = null;
  }
  const price = (x: CloudServer) => (x.size.monthly ? money(x.size.monthly) : '');

  function ask(a: Asked) {
    asked = a;
    askOpen = true;
  }
  async function run<T>(f: () => Promise<T>, said?: string) {
    try {
      const r = await f();
      if (r && typeof r === 'object' && 'servers' in (r as object)) cloud.s = r as never;
      if (said) app.say(said);
    } catch (e) {
      app.fail(e);
    }
  }
  /** Restart…: what it would stop is asked of the machine first, and said. */
  async function askRestart(x: CloudServer) {
    try {
      const u = await app.engine.call('machine.upkeep', { machineId: x.machineId });
      if (!u.helper) return void app.say(WC.noHelper(x.name));
      ask({ kind: 'restart', server: x, running: u.running });
    } catch (e) {
      app.fail(e);
    }
  }
  async function yes() {
    const a = asked;
    askOpen = false;
    if (!a) return;
    if (a.kind === 'restart') return void run(() => app.engine.call('machine.restart', { machineId: a.server.machineId, stops: a.running }), WC.restarting(a.server.name));
    if (a.kind === 'retry') return void run(() => app.engine.call('cloud.retry', { id: a.server.id }), WC.retried(a.server.name));
    if (a.kind === 'on') await run(() => app.engine.call('cloud.power', { id: a.server.id, on: true }), WC.switchedOn(a.server.name));
    else if (a.kind === 'off') await run(() => app.engine.call('cloud.power', { id: a.server.id, on: false }), WC.switchedOff(a.server.name));
    else if (a.kind === 'delete') await run(() => app.engine.call('cloud.delete', { id: a.server.id }), WC.deleted(a.server.name));
    else if (a.kind === 'other') await run(() => app.engine.call('cloud.delete', { provider: a.other.provider, providerId: a.other.providerId }), WC.deleted(a.other.name));
    else await run(() => app.engine.call('cloud.token', { provider: a.provider, token: '' }));
  }
  const title = $derived(
    !asked ? '' : asked.kind === 'on' ? WM.onTitle(asked.server.name) : asked.kind === 'retry' ? WC.retryTitle : asked.kind === 'restart' ? WC.restartTitle(asked.server.name) : asked.kind === 'off' ? WC.offTitle(asked.server.name) : asked.kind === 'delete' ? WC.deleteTitle(asked.server.name) : asked.kind === 'other' ? WC.deleteTitle(asked.other.name) : asked.provider === 'azure' ? WC.azureSignOutAsk : WC.forgetTokenAsk(PROVIDER[asked.provider]),
  );
  const text = $derived(
    !asked ? '' : asked.kind === 'retry' ? WC.retryText(asked.server.name, PROVIDER[asked.server.provider], price(asked.server), shape(asked.server), asked.server.place.name) : asked.kind === 'restart' ? WC.restartText(asked.running) : asked.kind === 'on' ? WM.onText(PROVIDER[asked.server.provider]) : asked.kind === 'off' ? (asked.server.existing ? WM.offMineText(PROVIDER[asked.server.provider]) : WC.offText(PROVIDER[asked.server.provider])) : asked.kind === 'delete' ? (asked.server.member ? WC.deleteText(PROVIDER[asked.server.provider]) : WC.deleteUnjoinedText(PROVIDER[asked.server.provider], price(asked.server))) : asked.kind === 'other' ? WC.deleteOtherText(PROVIDER[asked.other.provider]) : asked.provider === 'azure' ? WC.azureSignOutText : WC.forgetTokenText(PROVIDER[asked.provider]),
  );
  // Round 26 (Sam's 40): a row's state in a word with its dot, what runs on it, and each provider's state.
  function rowState(x: CloudServer): string {
    if (x.stage === 'joined' && !x.busy && x.power === 'on') return WR26S.running;
    if (x.stage === 'joined' && x.power === 'off' && !x.busy) return WR26S.stopped;
    return stateWord(x);
  }
  /** The threads working on a server now, from the threads this app already has. */
  const working = (machineId?: string) => (machineId ? app.peekShells(() => [...app.shells.values()].filter((t) => t.machineId === machineId && t.run === 'working').length) : 0);
  type Prov = CloudState['providers'][number];
  function provState(p: Prov): { word: string; tone: 'ok' | 'off' | 'warn'; line: string } {
    if (p.provider === 'azure') {
      if (p.token && !p.problem) return { word: WR26S.ready, tone: 'ok', line: p.account ? WR26S.azureReadyLine(p.account) : WR26S.readyLine };
      if (p.subscriptions?.length) return { word: WR26S.chooseSub, tone: 'warn', line: WR26S.azureChoose };
      if (p.problem) return { word: WR26S.needsSignIn, tone: 'warn', line: p.problem };
      return { word: WR26S.notSignedIn, tone: 'off', line: WR26S.azureNeeds };
    }
    if (p.token && p.problem) return { word: WR26S.needsNew, tone: 'warn', line: p.problem };
    if (p.token) return { word: WR26S.ready, tone: 'ok', line: WR26S.readyLine };
    return { word: WR26S.noToken, tone: 'off', line: p.provider === 'hetzner' ? WR26S.hetznerNeeds : WR26S.doNeeds };
  }
  /** Open: Settings → Agents on that computer, where its agents are signed in and kept up to date. */
  function openOn(machineId: string) {
    agentsWant.machine = machineId;
    app.settingsTab = 'agents';
  }
  const yesWord = $derived(!asked ? '' : asked.kind === 'on' ? WM.onYes : asked.kind === 'retry' ? WC.retryYes : asked.kind === 'restart' ? WC.restartYes : asked.kind === 'off' ? WC.offYes : asked.kind === 'token' ? (asked.provider === 'azure' ? WC.azureSignOut : WC.forgetToken) : WC.deleteYes);
</script>

<!-- Round 26 (Sam's 40, drawing 11-cloud.html, approved): the title and one sentence; with no servers, one card that
     says what a new one does with New server; with servers, "Your servers" with its count, Look again and New server,
     then a row per server: the provider's tile, its name and state, its size, place, what runs on it and its price,
     and its keys. Then the three providers as cards side by side, each with its state, what it needs and its one key.
     The foot note with the shield stays. Every state of before keeps a place: the set-up steps behind the state, a
     failure's Try again and Delete, her own machines with Set up Lumen…, and the servers made elsewhere. -->
<div class="tlp cldp cl23 cl26">
  {#if s && s.ready === 'not-built'}<p class="snote out tlwarn clwarn" role="status"><Icon name="lock" size={14} />{WC.notBuilt}</p>{/if}
  {#if s && s.ready === 'no-keystore'}<p class="snote out tlwarn clwarn" role="status"><Icon name="lock" size={14} />{WC.noKeystore}</p>{/if}

  {#if s?.servers.length || mine.length}
    <div class="cl26sec">
      <h4 class="hd">{WR26S.yourServers}<span class="cl26n num">{(s?.servers.length ?? 0) + mine.length}</span></h4>
      <span class="sp"></span>
      {#if ready && s?.providers.some((p) => p.token)}<button class="ib k clrefresh" aria-label={WD23.refresh} data-tip={WD23.refresh} aria-busy={refreshing} onclick={refresh}><Icon name="refresh-cw" size={15} /></button>{/if}
      {#if ready}<button class="btn pri sm k clnew" onclick={() => (making = true)}><Icon name="plus" size={14} />{WR26S.newServer}</button>{/if}
    </div>
    <div class="card cl26list">
      {#each s?.servers ?? [] as x (x.id)}
        {@const canPower = (x.stage === 'joined' || x.stage === 'setting-up') && !!x.power}
        {@const on = x.power === 'on' || x.power === 'starting'}
        {@const runs = working(x.machineId)}
        <div class="cl26row clrow" class:off={x.power === 'off'} data-id={x.id} data-stage={x.stage}>
          <CloudMark provider={x.provider} size={40} cls="cl26tile" />
          <div class="cl26main">
            <div class="cl26nm">
              <b class="clname ell">{x.name}</b>
              {#if x.setup && (settingUp(x) || x.stage === 'failed')}
                <!-- The state is the steps' key: its tip says the step, how long it has taken and its last line; a press (or a tap) opens every step and the log. -->
                <button type="button" class="cl26st clst k clstk {tone(x)}" aria-label={`${stateWord(x)}. ${WC.stepsOpen(x.name)}`} aria-describedby={hov?.id === x.id ? 'cl-hov' : undefined} data-hov={tipOf(x, Date.now())} onpointerenter={(e) => hovIn(e, x.id)} onpointerleave={hovOut} onfocus={(e) => { if ((e.currentTarget as HTMLElement).matches(':focus-visible')) hovAt(e.currentTarget as HTMLElement, x.id); }} onblur={hovOut} onkeydown={(e) => { if (e.key === 'Escape' && hov) { e.stopPropagation(); hovOut(); } }} onclick={(e) => { hovOut(); stepsFrom = e.currentTarget; stepsOf = x.id; }}>{#if tone(x) === 'busy'}<Icon name="loader-circle" size={12} />{:else if tone(x) === 'bad'}<Icon name="circle-x" size={12} />{/if}<span class="ell">{stateWord(x)}</span><Icon name="chevron-right" size={12} /></button>
              {:else}
                <span class="cl26st clst {tone(x)}">{#if tone(x) === 'busy'}<Icon name="loader-circle" size={12} />{:else}<i class="cl26dot" aria-hidden="true"></i>{/if}<span class="ell">{rowState(x)}</span></span>
              {/if}
              {#if x.existing}<span class="pchip clyours" data-tip={WM.yoursTip}>{WM.yours}</span>{/if}
            </div>
            <div class="cl26meta">{[shape(x), x.place.name, x.stage === 'joined' && x.power === 'on' ? (runs ? WR26S.threadsWorking(runs) : WR26S.nothingRuns) : '', x.size.monthly ? WR26S.aMonth(money(x.size.monthly)) : ''].filter(Boolean).join(' · ')}</div>
            {#if x.stage === 'setting-up' && !x.problem}<span class="clline">{x.runningAt ? WC.since(hm(x.runningAt)) + ' ' : ''}{WC.usually}</span>{/if}
            {#if x.problem}<span class="clline clbad" role={x.stage === 'failed' || x.stage === 'gone' || wrong(x) ? 'alert' : undefined}>{x.problem}</span>{/if}
          </div>
          <div class="cl26keys">
            {#if offersRetry(x) && !x.existing}
              <button type="button" class="btn pri sm k clretry" onclick={() => ask({ kind: 'retry', server: x })}>{WC.tryAgain}</button>
              <button type="button" class="btn out sm k red cldelsrv" onclick={() => ask({ kind: 'delete', server: x })}>{WC.deleteServer}</button>
            {:else if x.stage === 'gone'}
              <button type="button" class="btn out sm k" onclick={() => run(() => app.engine.call('cloud.forget', { id: x.id }), WC.forgotten(x.name))}>{WC.forget}</button>
            {:else if canPower}
              {#if on}
                {#if x.stage === 'joined' && x.machineId}<button type="button" class="btn out sm k clopen" data-tip={WR26S.openTip(x.name)} onclick={() => openOn(x.machineId!)}>{WR26S.open}</button>{/if}
                <button type="button" class="btn out sm k clpow" aria-disabled={!!x.busy || x.power === 'starting' || x.power === 'stopping'} onclick={() => power(x)}>{WR26S.stop}</button>
              {:else}
                <button type="button" class="btn out sm k clpow" aria-disabled={!!x.busy || x.power === 'stopping'} onclick={() => power(x)}>{WR26S.start}</button>
                {#if !x.existing}<button type="button" class="btn out sm k red cldel" aria-disabled={x.busy === 'delete'} onclick={() => ask({ kind: 'delete', server: x })}>{WR26S.delete}</button>{/if}
              {/if}
            {/if}
            {#if x.stage !== 'gone'}
              <Menu label={WC.more(x.name)} cls="ib k tlmore clmenu" tip={WC.more(x.name)} align="end">
                {#snippet button()}<Icon name="ellipsis" size={16} />{/snippet}
                {#if x.stage === 'joined' || x.stage === 'setting-up'}
                  {#if x.power === 'off'}
                    <DropdownMenu.Item class="pi" disabled={!!x.busy} onSelect={() => (x.existing ? ask({ kind: 'on', server: x }) : run(() => app.engine.call('cloud.power', { id: x.id, on: true }), WC.switchedOn(x.name)))}><Icon name="cl-power" size={15} />{WC.switchOn}</DropdownMenu.Item>
                  {:else}
                    {#if x.stage === 'joined' && x.machineId}<DropdownMenu.Item class="pi" disabled={!!x.busy} onSelect={() => askRestart(x)}><Icon name="refresh-cw" size={15} />{WC.restart}</DropdownMenu.Item>{/if}
                    <DropdownMenu.Item class="pi" disabled={!!x.busy} onSelect={() => ask({ kind: 'off', server: x })}><Icon name="cl-power" size={15} />{WC.switchOff}</DropdownMenu.Item>
                  {/if}
                  <DropdownMenu.Separator class="sepr" />
                {/if}
                {#if x.existing}
                  <DropdownMenu.Item class="pi clforget" onSelect={() => run(() => app.engine.call('cloud.forget', { id: x.id }), WM.forgotten(x.name))}><Icon name="x" size={15} />{WM.forgetMine}</DropdownMenu.Item>
                {:else}
                  <DropdownMenu.Item class="pi red" disabled={x.busy === 'delete'} onSelect={() => ask({ kind: 'delete', server: x })}><Icon name="cl-trash" size={15} />{WC.delete}</DropdownMenu.Item>
                {/if}
              </Menu>
            {/if}
          </div>
        </div>
      {/each}
      {#each mine as m (m.provider + m.providerId)}
        <div class="cl26row clrow clmrow" class:off={m.power === 'off'} data-id={m.providerId} data-lumen={m.member ? 'on' : m.ways?.length ? 'no' : 'cant'}>
          <CloudMark provider={m.provider} size={40} cls="cl26tile" />
          <div class="cl26main">
            <div class="cl26nm">
              <b class="clname ell">{m.name}</b>
              {#if m.member}
                <span class="cl26st clst ok"><i class="cl26dot" aria-hidden="true"></i><span class="ell">{WM.on}</span></span>
              {:else if m.ways?.length}
                <span class="cl26st clst clnot"><i class="cl26dot" aria-hidden="true"></i><span class="ell">{WD23.noLumen}</span></span>
              {:else}
                <span class="cl26st clst off"><i class="cl26dot" aria-hidden="true"></i><span class="ell">{WM.cant}</span></span>
              {/if}
              <span class="pchip clyours" data-tip={WM.yoursTip}>{WM.yours}</span>
            </div>
            <div class="cl26meta">{[m.cpus && m.memoryGb ? WC.sizeLine(m.cpus, m.memoryGb) : m.size ? (m.provider === 'hetzner' ? m.size.toUpperCase() : m.size) : '', m.place, m.system, m.power && m.power !== 'on' ? WM.power[m.power] : '', m.monthly ? WR26S.aMonth(money(m.monthly)) : ''].filter(Boolean).join(' · ')}</div>
            {#if m.why}<span class="clline">{m.why}</span>{/if}
          </div>
          <div class="cl26keys">
            {#if !m.member && m.ways?.length}<button class="btn out sm k clsetup" onclick={() => (mineOf = m)}>{WD23.setUp}</button>{/if}
          </div>
        </div>
      {/each}
    </div>
  {:else if cloud.read}
    <div class="card cl26none clnone">
      <span class="cl26ic" aria-hidden="true"><Icon name="cl-cloud" size={28} /></span>
      <span class="cl26nw"><b>{WR26S.noServers}</b><span>{WR26S.noServersLine}</span></span>
      {#if ready}<button class="btn pri k clnew" onclick={() => (making = true)}><Icon name="plus" size={15} />{WR26S.newServer}</button>{/if}
    </div>
  {/if}
  {#if s && ready && !s.relay}
    <p class="snote out tlwarn clwarn" role="status"><Icon name="wifi-off" size={14} /><span>{WC.noRelay} <button class="lk k" onclick={() => (app.settingsTab = 'devices')}>{WC.toDevices}</button></span></p>
  {/if}

  {#if s && ready}
    <!-- Each provider a card: its state with a dot, what it needs, and its key: Add a token…, Remove (and New token…
         when the provider refuses it), or Sign in with Microsoft / Sign out for Azure. -->
    <h4 class="hd tlh cl26h">{WR26S.providers}</h4>
    <div class="cl26pv cltokens cl23prv">
      {#each s.providers as p (p.provider)}
        {@const ps = provState(p)}
        <div class="card cl26pc cltrow" data-provider={p.provider}>
          <div class="cl26pt">
            <CloudMark provider={p.provider} size={30} cls="cl26ptile" />
            <b class="ell">{PROVIDER[p.provider]}</b>
            <span class="sp"></span>
            <span class="cl26st clst {ps.tone}"><i class="cl26dot" aria-hidden="true"></i><span class="ell">{ps.word}</span></span>
          </div>
          <p class="cl26pl" class:clbad={!!p.problem}>{ps.line}</p>
          <div class="cl26pk">
            {#if p.provider === 'azure'}
              {#if (p.token && p.problem) || p.subscriptions?.length}<button class="btn out sm k clnewtok" onclick={() => (making = p.provider)}>{p.subscriptions?.length ? WR26S.choose : WC.azureSignInAgain}</button>{/if}
              {#if p.token || p.account}<button class="btn out sm k" onclick={() => ask({ kind: 'token', provider: p.provider })}>{WD23.signOut}</button>
              {:else}<button class="btn out sm k cladd" onclick={() => (making = p.provider)}>{WD23.signInMs}</button>{/if}
            {:else}
              {#if p.token && p.problem}<button class="btn out sm k clnewtok" onclick={() => (making = p.provider)}>{WD23.newToken}</button>{/if}
              {#if p.token}<button class="btn out sm k red" onclick={() => ask({ kind: 'token', provider: p.provider })}>{WD23.removeToken}</button>
              {:else}<button class="btn out sm k cladd" onclick={() => (making = p.provider)}><Icon name="key-round" size={14} />{WD23.addToken}</button>{/if}
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
  <p class="snote out cl26foot"><Icon name="shield-check" size={16} /><span>{WR26S.foot}</span></p>

  {#if s?.others?.length}
    <h4 class="hd tlh">{WC.othersHead}</h4>
    <p class="snote out">{WC.othersLine}</p>
    <div class="tlcards">
      {#each s.others as o (o.provider + o.providerId)}
        <div class="card fl proj tlcard clother">
          <span class="tlic" aria-hidden="true"><Icon name="server" size={16} /></span>
          <span class="pn">
            <b class="mono clname">{o.name}</b>
            <span class="ell clwhere">{[PROVIDER[o.provider], o.provider === 'hetzner' ? o.size?.toUpperCase() : o.size, o.place].filter(Boolean).join(' · ')}</span>
          </span>
          <span class="pk"><button class="btn out sm k cldel" onclick={() => ask({ kind: 'other', other: o })}>{WC.delete}</button></span>
        </div>
      {/each}
    </div>
  {/if}
</div>

{#if hov && hovParts}
  <Portal>
    <div class="clhov" id="cl-hov" role="tooltip" style="left: {hov.left}px; bottom: {hov.bottom}px">
      <span class="clhw"><b>{hovParts.word}</b>{hovParts.took ? ' · ' + hovParts.took : ''}</span>
      {#if hovParts.last}<span class="clhl mono">{hovParts.last}</span>{/if}
    </div>
  </Portal>
{/if}

{#if stepsOf}
  <CloudSteps id={stepsOf} onClose={closeSteps} onRetry={(x) => { stepsOf = null; ask({ kind: 'retry', server: x }); }} onDelete={(x) => { stepsOf = null; ask({ kind: 'delete', server: x }); }} />
{/if}

{#if mineOf}
  <MineSheet machine={mineOf} onDone={() => (mineOf = null)} />
{/if}

{#if making}
  <CloudSheet start={typeof making === 'string' ? making : undefined} onDone={() => (making = false)} onDevices={() => (app.settingsTab = 'devices')} />
{/if}

<SetAsk bind:open={askOpen} title={title} text={text} yes={yesWord} kind={asked?.kind === 'token' || asked?.kind === 'restart' || asked?.kind === 'retry' || asked?.kind === 'on' ? 'pri' : 'danger'} cls="clask" onYes={yes} />
