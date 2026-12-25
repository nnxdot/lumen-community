<script lang="ts">
  // Notifications (docs/NOTIFY.md), as redrawn in round 23 (lumen-next-drawings/r23-settings/index.html
  // "notifications"; polish.html 11 and 12). Every alert in one card, plan limits included, each row with the mark and
  // colour the Inbox gives that state (alert-marks.ts); Quiet hours and Pause together, the quiet hours also on a bar
  // of the day (notify/QuietClock.svelte); the phones that get a push with Lumen closed (push/PushDevices.svelte, from
  // Devices). Money moved to Spending (Spending.svelte). Kept from before, though the drawing doesn't show them: on a
  // phone its own push switch, Live cards and Stay connected; the system's refusal; Linux's desktop line; on a
  // computer's app what closing the window does and Start at login.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { getShell } from '../../shell/index';
  import type { Shell, ShellPrefs } from '../../shell/types';
  import type { AlertKind, AlertSettings, AlertsSetParams } from '../../protocol/types';
  import { WN } from '../../words-notify';
  import PushSwitch from '../../push/PushSwitch.svelte';
  import StayConnected from '../../push/StayConnected.svelte';
  import LiveCards from '../../push/LiveCards.svelte';
  import PushDevices from '../../push/PushDevices.svelte';
  import Sounds from '../../notify/SoundSettings.svelte';
  import QuietClock from '../../notify/QuietClock.svelte';
  import { clockWord, inside } from '../../notify/quiet-clock';
  import './notify.css';
  import './r9.css';
  import { W9 } from './words-r9';
  import { WRA } from './words-r23s-alerts';
  import { ALERT_MARKS } from './alert-marks';
  import { limitsNow, setLimits } from './prefs-r9';
  import LinuxDesktop from './LinuxDesktop.svelte';
  import { WLX } from './words-linux';

  const app = useApp();
  const KINDS: AlertKind[] = ['request', 'question', 'failure', 'review'];
  let s = $state.raw<AlertSettings | null>(null);
  let read = $state(false);
  let shell = $state.raw<Shell | null>(null);
  let prefs = $state.raw<ShellPrefs | null>(null);
  let allowed = $state<'granted' | 'denied' | 'unknown'>('unknown');
  const has = $derived(app.has('alerts'));
  const mac = $derived(app.os === 'mac');
  // Linux with no tray icons (a plain GNOME): the choices say where Lumen Next is instead (words-linux.ts).
  const noTray = $derived(prefs?.linux?.tray === false);
  let limits = $state(limitsNow());

  $effect(() => {
    if (!has) {
      read = true;
      return;
    }
    void app.engine
      .call('alerts.get', {})
      .then((r) => (s = r.settings))
      .catch(() => {})
      .finally(() => (read = true));
    // Another device, or the tray's Pause, may change them while this is open.
    return app.engine.listen((f) => {
      if (f.event === 'alerts') s = (f.data as { settings: AlertSettings }).settings;
    });
  });
  $effect(() => {
    void getShell().then(async (sh) => {
      shell = sh;
      prefs = await sh.prefs().catch(() => null);
      allowed = await sh.notifyState().catch(() => 'unknown' as const);
    });
  });

  async function set(p: AlertsSetParams) {
    try {
      s = (await app.engine.call('alerts.set', p)).settings;
    } catch (e) {
      app.fail(e);
    }
  }
  async function setPrefs(p: Partial<ShellPrefs>) {
    if (!shell) return;
    try {
      prefs = await shell.setPrefs(p);
    } catch (e) {
      app.fail(e);
    }
  }

  // The quiet hours as times of day for the fields ("22:00"), and back. While they are off, the fields and the clock
  // still hold the times the switch will turn on.
  const hhmm = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
  const minutes = (t: string) => {
    const m = /^(\d{1,2}):(\d{2})/.exec(t);
    return m ? Math.min(23, +m[1]) * 60 + Math.min(59, +m[2]) : null;
  };
  let from = $state('22:00');
  let to = $state('07:00');
  $effect(() => {
    if (s?.quiet) {
      from = hhmm(s.quiet.from);
      to = hhmm(s.quiet.to);
    }
  });
  const same = $derived(from === to);
  const fromM = $derived(minutes(from) ?? 0);
  const toM = $derived(minutes(to) ?? 0);
  function quiet(on: boolean) {
    const f = minutes(from);
    const t = minutes(to);
    if (!on) return void set({ quiet: null });
    if (f === null || t === null || f === t) return;
    void set({ quiet: { from: f, to: t } });
  }
  function hours() {
    if (s?.quiet) quiet(true);
  }
  // The clock's handles: they move the fields as they go, and save once let go (or at each key).
  function moved(f: number, t: number, done: boolean) {
    from = hhmm(f);
    to = hhmm(t);
    if (done) hours();
  }
  // Now on this device's clock (the engine keeps the hours on the computer's; the drawing says so on the row).
  const nowM = $derived.by(() => {
    const d = new Date(app.minute);
    return d.getHours() * 60 + d.getMinutes();
  });
  const onNow = $derived(!!s?.quiet && inside(s.quiet.from, s.quiet.to, nowM));
  const span = $derived(WRA.quietSpan(clockWord(fromM), clockWord(toM)));
  const pauseText = $derived(noTray ? WRA.pauseTextNoTray : mac ? WRA.pauseTextMac : WRA.pauseText);
</script>

{#snippet mark(k: AlertKind | 'plan')}
  <span class="ntm rt-{ALERT_MARKS[k].tone}" aria-hidden="true"><Icon name={ALERT_MARKS[k].icon} size={14} /></span>
{/snippet}

<div class="nt r23a">
  {#if app.client}
    <PushSwitch {allowed} />
    <LiveCards />
    <StayConnected />
  {/if}
  {#if allowed === 'denied'}
    <p class="snote out ntnote" role="status"><Icon name="circle-alert" size={14} />{WN.denied}</p>
  {/if}
  <LinuxDesktop desktop={prefs?.linux} />

  <h4 class="hd">{WRA.tellHead}</h4>
  <div class="card r23ak">
    {#if s}
      {#each KINDS as k (k)}
        <button class="fl sw k" role="switch" aria-checked={s.kinds[k]} data-alert={k} onclick={() => set({ kinds: { [k]: !s!.kinds[k] } })}>
          {@render mark(k)}
          <span class="bx" class:on={s.kinds[k]}>{#if s.kinds[k]}<Icon name="check" size={10} />{/if}</span>
          <span class="swt"><b>{WRA.kinds[k]}</b></span>
        </button>
      {/each}
    {:else if read}
      <p class="fl ntwait">{WN.notRead}</p>
    {/if}
    <!-- The plan limit alerts are this device's own (prefs-r9), so they show whatever the engine is. -->
    <button class="fl sw k" role="switch" aria-checked={limits} data-alert="plan" onclick={() => { limits = !limits; setLimits(limits); }}>
      {@render mark('plan')}
      <span class="bx" class:on={limits}>{#if limits}<Icon name="check" size={10} />{/if}</span>
      <span class="swt"><b>{WRA.plan}</b><span>{WRA.planSub}</span></span>
    </button>
  </div>
  {#if s}<p class="snote out ntn2">{W9.noteLine1} {W9.noteLine2}</p>{/if}

  <Sounds />

  {#if s}
    <h4 class="hd">{WRA.quietHead}</h4>
    <div class="card r23aq">
      <div class="fl qrow" class:qoff={!s.quiet}>
        <span class="swt"><b id="nt-q">{WRA.quietRow}</b><span class="num">{s.quiet ? span : WRA.quietClock}{#if onNow}<em class="qnow">{` · ${WRA.onNow}`}</em>{/if}</span></span>
        <span class="qtimes">
          <input id="nt-from" class="field qt" type="time" step="900" aria-label={W9.fromLabel} bind:value={from} onchange={hours} />
          <span class="qto">{W9.to}</span>
          <input id="nt-to" class="field qt" type="time" step="900" aria-label={W9.toLabel} bind:value={to} onchange={hours} />
        </span>
        <button class="sw k qsw" role="switch" aria-checked={!!s.quiet} aria-disabled={!s.quiet && same} aria-describedby="nt-q" onclick={() => quiet(!s!.quiet)}>
          <span class="bx" class:on={!!s.quiet}>{#if s.quiet}<Icon name="check" size={10} />{/if}</span><span class="sr">{WRA.quietRow}</span>
        </button>
      </div>
      <QuietClock from={fromM} to={toM} on={!!s.quiet} now={nowM} onmove={moved} />
      {#if same}<p class="snote ntsame">{WN.sameTimes}</p>{/if}
      <button class="fl sw k" role="switch" aria-checked={s.paused} onclick={() => set({ paused: !s!.paused })}>
        <span class="bx" class:on={s.paused}>{#if s.paused}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WRA.pause}</b><span>{pauseText}</span></span>
      </button>
    </div>
  {/if}

  {#if s?.phoneIdleMinutes !== undefined && !app.guest}
    <h4 class="hd">While active on desktop</h4>
    <div class="card phone-activity">
      <button class="fl sw k" role="switch" aria-checked={!!s.alwaysPhone} onclick={() => set({ alwaysPhone: !s!.alwaysPhone })}>
        <span class="bx" class:on={s.alwaysPhone}>{#if s.alwaysPhone}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>Always notify my phone</b><span>{s.alwaysPhone ? 'Desktop activity won’t silence phone alerts. Quiet hours and Pause still apply.' : 'Keep my phone quiet while I’m using any linked computer running Lumen.'}</span></span>
      </button>
      {#if !s.alwaysPhone}
        <label class="fl idle-delay">
          <span class="swt"><b>Resume after inactivity</b></span>
          <select class="field" aria-label="Resume after inactivity" value={s.phoneIdleMinutes} onchange={e => set({ phoneIdleMinutes: Number(e.currentTarget.value) })}>
            {#each [1, 2, 5, 10] as minutes}
              <option value={minutes}>{minutes} {minutes === 1 ? 'minute' : 'minutes'}</option>
            {/each}
          </select>
        </label>
      {/if}
    </div>
    {#if !s.alwaysPhone}
      <p class="snote out">When you step away or lock your computer, your phone gets any approvals and questions still waiting for you. Other updates stay in Inbox.</p>
    {/if}
  {/if}

  {#if !app.client}<PushDevices />{/if}

  {#if prefs}
    <h4 class="hd">{WN.closeHead}</h4>
    <div class="opts sopts" role="radiogroup" aria-label={WN.closeHead}>
      <button class="opt k" class:on={!prefs.closeQuits} role="radio" aria-checked={!prefs.closeQuits} onclick={() => setPrefs({ closeQuits: false })}>
        <span class="r"></span><span><b>{noTray ? WLX.keepRunning : WN.keepRunning}</b>{mac ? WN.keepRunningMac : noTray ? WLX.keepRunningText : WN.keepRunningText}</span>
      </button>
      <button class="opt k" class:on={prefs.closeQuits} role="radio" aria-checked={prefs.closeQuits} onclick={() => setPrefs({ closeQuits: true })}>
        <span class="r"></span><span><b>{WN.quitOnClose}</b>{WN.quitOnCloseText}</span>
      </button>
    </div>
    <h4 class="hd">{WN.loginHead}</h4>
    <div class="card">
      <button class="fl sw k" role="switch" aria-checked={prefs.startAtLogin} onclick={() => setPrefs({ startAtLogin: !prefs!.startAtLogin })}>
        <span class="bx" class:on={prefs.startAtLogin}>{#if prefs.startAtLogin}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WN.loginHead}</b><span>{mac ? WN.loginTextMac : noTray ? WLX.loginText : WN.loginText}</span></span>
      </button>
    </div>
  {/if}
</div>

<style>
  .idle-delay { flex-wrap: wrap; gap: 10px; }
  .idle-delay .field { width: auto; max-width: 100%; margin-inline-start: auto; min-height: 36px; }
  .idle-delay .swt { min-width: min(140px, 100%); }
</style>
