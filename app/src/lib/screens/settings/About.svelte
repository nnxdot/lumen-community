<script lang="ts" module>
  declare const __LUMEN_BUILT__: string;
</script>

<script lang="ts">
  // About (polish10-computer p11): a head in the accent with Lumen's mark, the name and the version said once, with
  // whether it is up to date and Check now beside it; the updates' setting; this computer as a person reads it (its
  // name, its system, how long Lumen has run and the agents it found); Copy details for a report, which carries what
  // left the page (the engine's version, its protocol, where Lumen keeps its data); then What's New (SHELL-42), the
  // licences (SHELL-43) and the website. The version line pressed seven times opens Snake (SHELL-44).
  import './icons-r5';
  import './icons-r9';
  import './r9.css';
  import { onDestroy, onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Mark from '../../ui/Mark.svelte';
  import { WS } from '../../words-settings';
  import { WR, duration } from '../../words-settings-r5';
  import { W9 } from './words-r9';
  import { APP_VERSION, details, type EngineAbout } from '../../state/settings';
  import { shell } from '../../shell';
  import { getShell, knownShell } from '../../shell/index';
  import { openLog as openLogFile, shellPid } from './shell-r5';
  import type { Cost } from '../../protocol/types';
  import { age } from '../../time';
  import { checkNow, ups } from '../../state/updates.svelte';
  import Updates from './Updates.svelte';
  import ReleasePanel from '../../updates/ReleasePanel.svelte';
  import { live, refresh } from '../../updates/store.svelte';
  import Analytics from './Analytics.svelte';
  import { presses } from './snake-game';
  import { r9 } from './r9-state.svelte';
  import { ensureHost } from './start-r9.svelte';
  import { WAB } from '../../words-about';
  import { readPhone, type ThisPhone } from './this-phone';
  import { crashLines } from '../../phone/crash-note';
  // Round 23 settings (lane rest): the drawing's words, and the three lines of what this build brought (polish 22).
  import { WRS } from './words-r23s-rest';
  import { buildLines } from './about-r23s';
  import { WHATS_NEW } from './words-r9';
  import './about-r23s.css';

  let { about, read }: { about: EngineAbout | null; read: boolean } = $props();
  const app = useApp();
  const a = $derived(about?.about);
  const self = $derived(app.machines.find((m) => m.self));
  const local = $derived(shell.on && !app.client);
  const found = $derived(app.agents.filter((x) => x.installed).length);
  // Round 15 (lane about): on a phone, a tablet or a Fold, the device in the hand is its own card, from the shell; the
  // computer it steers is the card after it, "Connected to".
  let phone = $state.raw<ThisPhone | null>(null);
  const phoneSystem = $derived(phone ? WAB.systemLine(WS.osName(phone.os), phone.version) : '');
  const built = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' }).format(new Date(`${__LUMEN_BUILT__}T12:00:00Z`));

  // ---------- the update's state, said in the head (the computer's own app only) ----------
  // svelte-ignore state_referenced_locally
  const has = app.has('updates');
  const st = has ? ups(app) : null;
  const u = $derived(st?.s ?? null);
  const here = $derived(!app.client);
  const cannot = $derived(!!u && here && u.carrier === 'app' && st?.shell !== null && st?.shell !== undefined && !st.shell.canUpdate && u.setUp);
  const inHead = $derived(!!u && here && u.setUp && !cannot);
  const busy = $derived(u?.phase === 'checking' || u?.phase === 'downloading' || u?.phase === 'installing');
  const ago = (at: number) => {
    const x = age(at, app.minute);
    return x === 'now' ? 'just now' : /^\d+[mhd]$/.test(x) ? `${x} ago` : `on ${x}`;
  };
  const headState = $derived.by((): { icon: string; text: string; sub?: string } | null => {
    if (!u || !inHead) return null;
    if (u.phase === 'checking') return { icon: 'refresh-cw', text: W9.checking };
    if (u.offer && u.phase === 'ready') return { icon: 'circle-check', text: W9.updateReady(u.offer.version) };
    if (u.offer) return { icon: 'arrow-down', text: W9.updateOut(u.offer.version) };
    if (u.error) return null;
    return { icon: 'circle-check', text: W9.upToDate, sub: u.checkedAt ? W9.looked(ago(u.checkedAt)) : W9.neverLooked };
  });
  // What this build brought: the notes of the update that brought it, else What's New's own list.
  const patch = $derived(live.device?.view?.active?.payload);
  const notes = $derived(app.client ? (live.device?.release?.build === live.device?.build ? live.device?.release?.notes : undefined) : u?.changed && u.changed.build === u.build ? u.changed.notes : undefined);
  const lines = $derived(buildLines(notes, WHATS_NEW.map((x) => x.title)).slice(0, patch?.aboutLines ?? 3));
  const version = $derived(W9.versionLine(APP_VERSION, app.client ? (live.device?.build ? String(live.device.build) : null) : u?.carrier === 'app' && u.build ? String(u.build) : null, built));

  // ---------- the live line: how long Lumen has run, what it costs (in its tooltip) ----------
  type Read = { at: number; wall: number; engine?: Cost; app?: Cost };
  let last = $state.raw<Read | null>(null);
  let share = $state.raw<{ engine: number | null; app: number | null }>({ engine: null, app: null });
  let pid: number | null = null;
  let timer: ReturnType<typeof setInterval> | undefined;
  let gone = false;
  const pct = (x?: Cost, y?: Cost, ms = 0) => (x && y && ms > 0 ? Math.max(0, ((y.cpuMs - x.cpuMs) / ms) * 100) : null);
  async function readCost() {
    if (!app.has('cost')) return;
    try {
      const r = await app.engine.call('engine.cost', pid !== null && !app.client ? { appPid: pid } : {});
      if (gone) return;
      const now: Read = { at: performance.now(), wall: Date.now(), ...r };
      if (last) share = { engine: pct(last.engine, now.engine, now.at - last.at), app: pct(last.app, now.app, now.at - last.at) };
      last = now;
    } catch {
      /* an engine that cannot say: the line keeps what it had */
    }
  }
  function run() {
    clearInterval(timer);
    timer = undefined;
    if (document.visibilityState !== 'visible') return;
    void readCost();
    timer = setInterval(readCost, 3000);
  }
  onMount(() => {
    // What's New, Licences and Snake draw over the app from their own place (R9Host.svelte).
    ensureHost(app);
    if (app.client) void readPhone().then((x) => !gone && (phone = x));
    void (async () => {
      pid = local ? await shellPid() : null;
      if (!gone) run();
    })();
    document.addEventListener('visibilitychange', run);
  });
  onDestroy(() => {
    gone = true;
    clearInterval(timer);
    document.removeEventListener('visibilitychange', run);
  });
  const costTip = $derived([last?.engine ? WR.cost(WR.engineWord, share.engine, last.engine.memBytes) : '', last?.app ? WR.cost(WR.appWord, share.app, last.app.memBytes) : ''].filter(Boolean).join(' · '));
  const system = $derived(a ? W9.systemIs(WS.osName(a.os), a.arch) : '');

  async function openFolder() {
    try {
      if (!(await shell.openLogs())) app.warn(WS.logsNone);
    } catch (e) {
      app.fail(e);
    }
  }
  async function openLog() {
    try {
      if (!(await openLogFile())) app.warn(WS.logsNone);
    } catch (e) {
      app.fail(e);
    }
  }
  function copy() {
    try {
      // p11: what left the page stays here: the engine's version and protocol (details). The data folder's path is
      // not: the details promise no path (SETTINGS.md); Open the data folder reaches it on the computer.
      // Round 16 (lane android): a phone's details end with its last crash notes (phone/crash-note.ts), if any.
      const notes = app.client ? crashLines().map((l) => `${l}\n`).join('') : '';
      navigator.clipboard?.writeText(details(app, about, phone) + notes).catch(() => {});
    } catch {
      /* no clipboard */
    }
    app.say(WS.detailsCopied);
  }
  function site(downloads: boolean | Event = false) {
    const url = downloads === true ? 'https://lumen.nnx.fyi/#get' : 'https://lumen.nnx.fyi';
    const s = knownShell;
    if (s) void s.openLink(url);
    else void getShell().then((x) => x.openLink(url));
  }
  const seven = presses();
  const press = () => seven(performance.now()) && (r9.snake = true);
</script>

<h4 class="hd sr">{WS.aboutHead}</h4>
<!-- Round 23 settings (index.html "about", polish 22): one card that opens on what's new: Lumen's mark, the build and
     its update state, three lines of what this build brought, Copy details beside the version it copies and Check now;
     then the updates' two settings in the same card. -->
<div class="card abhd">
  <div class="abtop">
    <span class="abt2"><Mark size={44} /></span>
    <span class="abtx2">
      <span class="abn2">{WS.app}</span>
      <span class="abvrow">
        <!-- SHELL-44: the version line pressed seven times opens a small game. -->
        <button class="abvl num k" onclick={press}>{version}</button>
        {#if headState}<span class="abst" role="status"><span class="abdot" class:wait={headState.icon !== 'circle-check' || !!u?.offer} aria-hidden="true"></span><span class="ell">{headState.text}{#if headState.sub}<span class="num">{' · '}{headState.sub}</span>{/if}</span></span>{/if}
      </span>
      {#if lines.length}
        {#if patch?.aboutNote}<span class="abnewh">{patch.aboutNote}</span>{/if}
        <span class="abnewh">{WRS.newIn}</span>
        <ul class="abnew">{#each lines as l, i (i)}<li>{l}</li>{/each}</ul>
      {/if}
    </span>
    <span class="abks">
      <button class="btn out k" data-tip={app.client ? WAB.copyText : W9.copyText} onclick={copy}><Icon name="copy" size={15} />{WRS.copyDetails}</button>
      {#if headState}<button class="btn out abchk k" disabled={busy} onclick={() => { void checkNow(app); if (live.device?.enabled) void refresh('check'); }}><Icon name="refresh-cw" size={15} />{W9.checkNow}</button>{/if}
    </span>
  </div>
  {#if has}<Updates inHead={inHead} bare />{/if}
</div>

<ReleasePanel />

<Analytics />

{#if app.client}
  <h4 class="hd">{WAB.thisPhone}</h4>
  <div class="card abone">
    <span class="abic" aria-hidden="true"><Icon name="smartphone" size={16} /></span>
    <span class="abot"><b class="ell bidi">{#if phone?.name}{phone.name}{:else}<span class="nd">—</span>{/if}</b><span class="ell">{[phone ? phoneSystem : '', WAB.appLine(APP_VERSION)].filter(Boolean).join(' · ')}</span></span>
    {#if phone?.os === 'android'}<button class="btn out k" onclick={() => site(true)}>Android downloads</button>{/if}
  </div>
{/if}
<h4 class="hd">{app.client ? WAB.connectedTo : WR.thisComputer}</h4>
<div class="card abone">
  <span class="abic" aria-hidden="true"><Icon name="monitor" size={16} /></span>
  <span class="abot">
    <b class="ell bidi" data-tip={a && self && a.hostName !== self.name ? a.hostName : undefined}>{self?.name ?? app.machineName}</b>
    <span class="ell" data-tip={costTip || undefined}>{#if a || !read}{WRS.computerLine(system, a ? WR.running(duration(Math.max(last?.wall ?? 0, app.now) - a.startedAt)).replace(/^Running/, 'running') : '', found)}{#if app.client}{' · '}<span class="num">{WAB.engine} {a?.version ?? app.info?.version ?? '—'}</span>{/if}{:else}<span class="nd" data-tip={WS.notRead}>—</span>{/if}</span>
  </span>
  {#if a}<span class="gd" aria-hidden="true"></span>{/if}
</div>
{#if local}
  <div class="ablinks">
    <button class="lk k" onclick={openFolder}>{W9.openData}</button>
    <button class="lk k" onclick={openLog}>{WR.logs}</button>
  </div>
{/if}

<h4 class="hd">{W9.moreHead}</h4>
<div class="card abmore">
  <button class="fl abrow k" onclick={() => (r9.whatsNew = true)}><Icon name="s9-sparkles" size={16} class="dim" /><span class="swt"><b>{W9.whatsNew}</b><span>{W9.whatsNewLine}</span></span><Icon name="chevron-right" size={16} class="dim" /></button>
  <button class="fl abrow k" onclick={() => (r9.licences = true)}><Icon name="s9-scroll" size={16} class="dim" /><span class="swt"><b>{W9.licences}</b><span>{W9.licencesLine}</span></span><Icon name="chevron-right" size={16} class="dim" /></button>
  <button class="fl abrow k" onclick={site}><Icon name="globe" size={16} class="dim" /><span class="swt"><b>{W9.website}</b><span>{W9.websiteLine}</span></span><Icon name="external-link" size={15} class="dim" /></button>
</div>
