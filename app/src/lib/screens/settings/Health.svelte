<script lang="ts">
  // Settings, Health (HEALTH.md; CONNECT-31, 32, 34, 46, 53 to 56, 26, SHELL-39, 40, 41): Check Lumen with each check
  // in a line and Repair for what is safe to fix; Repair by itself and what it did; backups with Back up now, Restore and
  // Reset Workspace; the diagnostics file she reads whole before she saves it; crash records, the engine's and this
  // app's; the lumen command on PATH (the computer's own app); and a restart of the engine, from any device of hers.
  // Loaded the first time the part opens, with its stylesheet; nothing of it is in the first script.
  // Round 23 (lane health, R23S-HEALTH.md): it opens on one status line of four pills (polish 14), each opening its own
  // part; what Lumen fixed by itself is one row with its history behind it; the backups' last 14 days as bars over the
  // two newest (15); crashes, when there are any, grouped by cause with the details one press away (16); the lumen
  // command and the restart in the … menu.
  import './health.css';
  import Analytics from './Analytics.svelte';
  import './health-r23s.css';
  import { DropdownMenu } from 'bits-ui';
  import Menu from '../../ui/Menu.svelte';
  import { WR } from './words-r23s-health';
  import { backupDays, backupPill, checkPill, crashPill, fixedPill, groupCrashes, type BackupDay, type Crash, type Pill } from './health-parts';
  import './icons-health';
  import { onDestroy, untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { getShell } from '../../shell/index';
  import { shell as tauri } from '../../shell';
  import type { BackupInfo, BackupLook, HealthCheck, HealthLevel, HealthRun, HealthState } from '../../protocol/types';
  import { WH } from './words-health';
  import { appCrashes, clearAppCrashes, markCrashesSeen, onCrash } from './health-crash';
  import HealthReport from './HealthReport.svelte';
  import R9Sheet from './R9Sheet.svelte';
  import RecoveredList from '../../recover/RecoveredList.svelte';
  import { WRC } from '../../recover/words-recover';

  const app = useApp();
  const has = $derived(app.has('health'));
  const touch = $derived(app.layout !== 'computer');
  // A device steering a computer names it; the computer's own app says "this computer".
  const far = $derived(app.client ? (app.machines.find((m) => m.self)?.name ?? app.machineName ?? null) : null);
  let st = $state.raw<HealthState | null>(null);
  let read = $state(false);
  let run = $state.raw<HealthRun | null>(null);
  let busy = $state<'check' | 'repair' | 'backup' | 'cli' | null>(null);
  let sheet = $state<'report' | 'restore' | 'reset' | 'restart' | 'did' | 'backups' | 'term' | null>(null);
  let look = $state.raw<BackupLook | null>(null);
  let resetStep = $state(1);
  let mine = $state.raw(appCrashes());
  // Round 28 (Sam's 121): an error of this app's kept while Health is open shows in place (its group keeps its key,
  // so a row's details stay open), not at the next visit.
  $effect(() => onCrash(() => (mine = appCrashes())));

  // Round 16 (recover): why it couldn't be read, said with Try again; a page never left blank while it waits.
  let why = $state('');
  // Round 28 (Sam's 121, "it re-renders … when i click almost anything"): reads overlap (each of Repair by itself's
  // events reads again, and so does a key that changed something), and a slow engine answered an older read after a
  // newer one or after a key's own answer: the switch went back, rows came and went, then came back. Each read and
  // each change is numbered; an answer older than what is shown is dropped.
  let asked = 0;
  let shownAt = 0;
  /** Takes an answer to the ask numbered `n`, unless something newer is shown already. */
  function take(n: number, next: HealthState) {
    if (n < shownAt) return false;
    shownAt = n;
    st = next;
    return true;
  }
  async function load() {
    const n = ++asked;
    try {
      const next = await app.engine.call('health.get', {});
      if (!take(n, next)) return;
      why = '';
      if (!run && next.lastRun) run = next.lastRun;
    } catch (e) {
      why = e instanceof Error ? e.message : String(e);
    } finally {
      read = true;
    }
  }
  function readAgain() {
    read = false;
    void load();
  }
  // What the engine recovered is listed apart; Done by itself keeps the rest.
  const did = $derived((st?.did ?? []).filter((d) => d.check !== 'recovered'));
  const recovered = $derived((st?.did ?? []).filter((d) => d.check === 'recovered'));
  $effect(() => {
    if (!has) {
      read = true;
      return;
    }
    // Round 28 (121): nothing the read touches is followed: only whether the engine has Health starts it again.
    untrack(() => {
      void load();
      markCrashesSeen();
    });
    return app.engine.listen((f) => {
      if (f.event === 'health.did') void load();
    });
  });
  // Round 16 (recover): the connection back after it closed (the engine started again, or answers again): read again.
  let lastStatus = app.status;
  $effect(() => {
    const now = app.status;
    if (now === 'open' && lastStatus !== 'open' && has) void load();
    lastStatus = now;
  });
  let gone = false;
  onDestroy(() => (gone = true));

  // ---------- Check Lumen and Repair ----------
  const LEVEL_ICON: Record<HealthLevel, string> = { ok: 'circle-check', warn: 's9h-alert', fail: 'circle-x', fixed: 's9h-wrench', couldnt: 'circle-alert' };
  const wrong = (c: HealthCheck) => c.level === 'warn' || c.level === 'fail' || c.level === 'couldnt';
  const shown = $derived(run?.checks ?? []);
  // Wrong first, then what Repair fixed, then the fine ones, which fold away behind one key.
  const ORDER: Record<HealthLevel, number> = { fail: 0, couldnt: 1, warn: 2, fixed: 3, ok: 4 };
  const sorted = $derived([...shown].sort((a, b) => ORDER[a.level] - ORDER[b.level]));
  let showFine = $state(false);
  const fine = $derived(sorted.filter((c) => c.level === 'ok').length);
  const listed = $derived(showFine || fine === sorted.length ? sorted : sorted.filter((c) => c.level !== 'ok'));
  const toLook = $derived(shown.filter(wrong).length);
  const fixable = $derived(run?.kind === 'look' && shown.some((c) => c.fix && wrong(c)));
  const fixed = $derived(shown.filter((c) => c.level === 'fixed').length);
  const ago = (at: number) => {
    const m = Math.max(0, Math.round((app.minute - at) / 60_000));
    if (m < 1) return 'just now';
    if (m < 60) return `${m} min ago`;
    const h = Math.round(m / 60);
    if (h < 36) return `${h} h ago`;
    return `${Math.round(h / 24)} days ago`;
  };
  const summary = $derived.by(() => {
    if (!run) return null;
    if (run.kind === 'repair') return { text: toLook === 0 && fixed === 0 ? WH.allWell : WH.repaired(fixed, toLook), sub: WH.repairedAt(ago(run.at)), ok: toLook === 0 };
    return { text: toLook === 0 ? WH.allWell : WH.toLook(toLook), sub: run.kind === 'byItself' ? WH.byItselfAt(ago(run.at)) : WH.checkedAt(ago(run.at)), ok: toLook === 0 };
  });
  async function check(kind: 'check' | 'repair') {
    if (busy) return;
    busy = kind;
    try {
      const r = await app.engine.call(kind === 'check' ? 'health.check' : 'health.repair', {});
      if (gone) return;
      run = r;
      openCheck = true;
      void load();
    } catch (e) {
      app.fail(e);
    } finally {
      busy = null;
    }
  }
  function goTo(part: string) {
    if (part === 'agents' || part === 'devices') app.settingsTab = part;
  }
  function copyResults() {
    if (!run) return;
    const t = run.checks.map((c) => `${WH.level[c.level]}: ${c.title}. ${c.words}`).join('\n');
    navigator.clipboard?.writeText(t).catch(() => {});
    app.say(WH.copied);
  }

  // ---------- Repair by itself ----------
  async function setSelf() {
    if (!st) return;
    try {
      const n = ++asked;
      take(n, await app.engine.call('health.set', { selfRepair: !st.selfRepair }));
    } catch (e) {
      app.fail(e);
    }
  }

  // ---------- backups ----------
  const day = (at: number) => {
    const d = new Date(at);
    const t = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(d);
    const today = new Date(app.minute);
    const same = (a: Date, b: Date) => a.toDateString() === b.toDateString();
    const yest = new Date(app.minute - 86_400_000);
    if (same(d, today)) return `Today, ${t}`;
    if (same(d, yest)) return `Yesterday, ${t}`;
    return `${new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', ...(d.getFullYear() !== today.getFullYear() ? { year: 'numeric' } : {}) }).format(d)}, ${t}`;
  };
  /** In a sentence: "yesterday at 16:15", "20 Nov at 17:30". */
  const daySay = (at: number) => {
    const [d, t] = day(at).split(', ');
    return `${d === 'Today' || d === 'Yesterday' ? d.toLowerCase() : d} at ${t}`;
  };
  const size = (b: number) => (b >= 1048576 ? `${(b / 1048576).toFixed(1)}\u00a0MB` : `${Math.max(1, Math.round(b / 1024))}\u00a0KB`);
  const bks = $derived(st?.backups ?? []);
  async function backupNow() {
    if (busy) return;
    busy = 'backup';
    try {
      await app.engine.call('backup.make', {});
      app.say(WH.backedUp);
      await load();
    } catch (e) {
      app.fail(e);
    } finally {
      busy = null;
    }
  }
  async function askRestore(b: BackupInfo) {
    try {
      look = await app.engine.call('backup.look', { id: b.id });
      sheet = 'restore';
    } catch (e) {
      app.fail(e);
    }
  }
  async function restore() {
    if (!look) return;
    const id = look.backup.id;
    sheet = null;
    try {
      await app.engine.call('backup.restore', { id });
      app.warn(WH.restoring);
    } catch (e) {
      app.fail(e);
    }
  }
  async function reset() {
    sheet = null;
    try {
      await app.engine.call('backup.reset', { sure: true });
      app.warn(WH.resetting);
    } catch (e) {
      app.fail(e);
    }
  }
  async function saveCopy(b: BackupInfo) {
    try {
      const folder = tauri.on ? await tauri.pickFolder(WH.saveCopy) : null;
      if (!folder) return;
      const r = await app.engine.call('backup.save', { id: b.id, folder });
      app.say(WH.savedTo(r.path));
    } catch (e) {
      app.fail(e);
    }
  }
  async function fromFile() {
    try {
      const sh = await getShell();
      const [path] = sh.byPath ? await sh.pickFiles() : [];
      if (!path) return;
      const b = await app.engine.call('backup.import', { path });
      await load();
      await askRestore(b);
    } catch (e) {
      app.fail(e);
    }
  }

  // ---------- crash records ----------
  const crashes = $derived<Crash[]>([...(st?.crashes ?? []), ...mine.map((c) => ({ ...c, app: true }))].sort((a, b) => b.at - a.at));
  // Round 23 (16): the same crash many times is one row; its details open in place.
  const groups = $derived(groupCrashes(crashes));
  let openCrash = $state<string | null>(null);
  /** "today 09:58", "yesterday 23:40", "20 Nov 17:30": a time inside a line. */
  const dayIn = (at: number) => {
    const [d, t] = day(at).split(', ');
    return `${d === 'Today' || d === 'Yesterday' ? d.toLowerCase() : d} ${t}`;
  };

  // ---------- round 23: the status line's four pills (14), each opening its own part ----------
  // The checks show under the pills once a check ran here, or when the last one left something to look at.
  let openCheck = $state<boolean | null>(null);
  const checksOpen = $derived(openCheck ?? toLook > 0);
  const pills = $derived.by<Pill[]>(() => {
    if (!st) return [];
    const c = crashPill(crashes, app.minute);
    return [checkPill(run, ago, st.lastLook), fixedPill(st.did, st.selfRepair, app.minute), backupPill(bks, app.minute), ...(c ? [c] : [])];
  });
  let secFixed = $state<HTMLElement>();
  let secBackups = $state<HTMLElement>();
  let secCrashes = $state<HTMLElement>();
  function openPill(p: Pill) {
    if (p.id === 'check') {
      openCheck = !checksOpen;
      return;
    }
    const el = p.id === 'fixed' ? secFixed : p.id === 'backups' ? secBackups : secCrashes;
    el?.scrollIntoView({ block: 'start' });
    el?.focus({ preventScroll: true });
  }
  const lastFixed = $derived(did.find((d) => d.outcome === 'done') ?? did[0] ?? null);

  // ---------- round 23: the backups' last 14 days (15) ----------
  const days = $derived(backupDays(bks, app.minute));
  const dateOf = (at: number) => new Intl.DateTimeFormat('en-GB', { weekday: 'short', day: 'numeric', month: 'short' }).format(new Date(at));
  const dayTip = (d: BackupDay) => (d.b ? WR.dayOne(dateOf(d.at), size(d.b.bytes), d.hand) : d.thinned ? WR.dayThinned(dateOf(d.at)) : WR.dayNone(dateOf(d.at)));
  const anyThinned = $derived(days.some((d) => d.thinned));
  const anyNone = $derived(days.some((d) => !d.b && !d.thinned));
  const anyHand = $derived(days.some((d) => d.hand));
  async function clearCrashes() {
    try {
      if (st?.crashes.length) {
        const n = ++asked;
        take(n, await app.engine.call('health.clearCrashes', {}));
      }
      clearAppCrashes();
      mine = [];
      app.say(WH.cleared);
    } catch (e) {
      app.fail(e);
    }
  }

  // ---------- the lumen command ----------
  const cli = $derived(st?.cli ?? null);
  async function setPath(on: boolean) {
    if (busy) return;
    busy = 'cli';
    try {
      const c = await app.engine.call('cli.path', { on });
      if (st) st = { ...st, cli: c };
      app.say(on ? WH.termAdded : WH.termRemoved);
    } catch (e) {
      app.fail(e);
    } finally {
      busy = null;
    }
  }

  // ---------- restart ----------
  async function restart() {
    sheet = null;
    try {
      await app.engine.call('engine.restart', {});
      app.warn(WH.restarting);
    } catch (e) {
      app.fail(e);
    }
  }
</script>

<div class="hl">
  <Analytics />
  {#if !has}
    <div class="emptybox">{WH.older}</div>
  {:else if !st && read}
    <div class="emptybox hlwhy" role="alert">
      <span><b>{WH.notRead}</b>{#if why}<small>{why}</small>{/if}</span>
      <button class="btn out k" onclick={readAgain}><Icon name="refresh-cw" size={14} />{WRC.readAgain}</button>
    </div>
    <div class="card"><RecoveredList engine={[]} {day} /></div>
  {:else if !st}
    <div class="emptybox" aria-busy="true">{WRC.waiting}</div>
  {:else if st}
    <!-- One status line: four pills, each opening its own part (14), Check now, Repair when there is something it
         can fix, and the … menu (the lumen command, the restart). -->
    <div class="card hlcheck" aria-busy={busy === 'check' || busy === 'repair'}>
      <div class="hlsum hlpills" role="group" aria-label={WR.status}>
        <span class="hlpl">
          {#each pills as p (p.id)}
            <button
              class="hlpill t-{p.tone} k"
              data-pill={p.id}
              aria-label="{p.text}. {p.id === 'check' && checksOpen ? WR.hideChecks : WR.opens[p.id]}"
              aria-expanded={p.id === 'check' ? checksOpen : undefined}
              onclick={() => openPill(p)}><Icon name={p.icon} size={13} /><span class="ell">{p.text}</span></button>
          {/each}
        </span>
        <span class="hlsk">
          {#if fixable || busy === 'repair'}
            <button class="btn pri k" disabled={!!busy} onclick={() => check('repair')}>
              <Icon name={busy === 'repair' ? 'loader-circle' : 's9h-wrench'} size={15} class={busy === 'repair' ? 'spin' : ''} />{busy === 'repair' ? WH.repairing : WH.repair}
            </button>
          {/if}
          <button class="btn out k hlchk" disabled={!!busy} onclick={() => check('check')}>
            <Icon name={busy === 'check' ? 'loader-circle' : 'refresh-cw'} size={15} class={busy === 'check' ? 'spin' : ''} />{busy === 'check' ? WH.checking : WH.checkNow}
          </button>
          <Menu label={WR.more_} tip={WR.more_} cls="btn out ib k hlmenu">
            {#snippet button()}<Icon name="ellipsis" size={16} />{/snippet}
            {#if cli && !app.client}
              <DropdownMenu.Item class="pi" onSelect={() => (sheet = 'term')}><Icon name="terminal" />{cli.onPath ? WR.onPath : WR.addPath}</DropdownMenu.Item>
            {/if}
            <DropdownMenu.Item class="pi" onSelect={() => (sheet = 'restart')}><Icon name="s9h-rotate" />{far ? WR.restartOn(far) : WR.restart}</DropdownMenu.Item>
          </Menu>
        </span>
      </div>
      {#if !run && checksOpen}
        <p class="hlline hlnever">{st.lastLook ? WR.noResults : WH.never}</p>
      {/if}
      {#if run && checksOpen}
        <ul class="hlrows">
          {#each listed as c (c.id)}
            <li class="hlr lv-{c.level}" data-check={c.id}>
              <span class="hli" title={WH.level[c.level]}><Icon name={LEVEL_ICON[c.level]} size={15} /></span>
              <span class="hlt">
                <b>{c.title}</b>
                <span class="hlw">{c.words}</span>
                {#if c.fix && wrong(c) && run.kind === 'look'}<span class="hlf">{WH.repairWould(c.fix)}</span>{/if}
              </span>
              {#if c.go && WH.go[c.go] && wrong(c)}
                <button class="lk k hlgo" onclick={() => goTo(c.go!)}>{WH.openPart(WH.go[c.go])}<Icon name="chevron-right" size={14} /></button>
              {/if}
            </li>
          {/each}
        </ul>
        <div class="hlfoot">
          {#if summary}<span class="hlwhen">{summary.sub}</span>{/if}
          {#if fine && fine < sorted.length}<button class="lk k hlfine" aria-expanded={showFine} onclick={() => (showFine = !showFine)}><Icon name={showFine ? 'chevron-up' : 'chevron-down'} size={14} />{showFine ? WH.hideFine : WH.showFine(fine)}</button>{/if}
          <span class="sp"></span>
          <button class="lk k" onclick={copyResults}><Icon name="copy" size={14} />{WH.copyResults}</button>
        </div>
      {/if}
    </div>

    <!-- By itself: the switch, and what it last fixed with its history behind one key. -->
    <h4 class="hd" tabindex="-1" bind:this={secFixed}>{WR.byItself}</h4>
    <div class="card hlself">
      <button class="fl sw k hlsw" role="switch" aria-checked={st.selfRepair} onclick={setSelf}>
        <span class="bx" class:on={st.selfRepair}>{#if st.selfRepair}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WH.selfRowB}</b><span>{WH.selfLine}</span></span>
      </button>
      <div class="hlrow hllast">
        <span class="swt"><b>{WR.lastFixed}</b><span class:no={lastFixed?.outcome === 'couldnt'}>{#if lastFixed}{#if lastFixed.outcome === 'couldnt'}<em class="hlno">{WH.didCouldnt}</em> {/if}{WR.lastFixedLine(day(lastFixed.at), lastFixed.words)}{:else}{WR.lastNone}{/if}</span></span>
        {#if did.length || recovered.length}<button class="lk k hlhist" onclick={() => (sheet = 'did')}>{WR.history}</button>{/if}
      </div>
      <!-- Round 16 (recover): what the app and the engine set right on their own, shown when there is one. -->
      <RecoveredList engine={recovered} {day} hideEmpty />
    </div>

    <!-- Backups: the last 14 days as bars (15), the two newest, then the keys. -->
    <div class="hdr hlhdr">
      <h4 class="hd" tabindex="-1" bind:this={secBackups}>{WH.backupsHead}</h4>
      <span class="hlnote">{WR.keptNote}</span>
    </div>
    <div class="card hlbk">
      {#if bks.length}
        <div class="hltl" role="group" aria-label={WR.timeline}>
          {#each days as d (d.at)}
            {#if d.b}
              <button class="hlday k" class:hand={d.hand} class:today={d.today} title={dayTip(d)} aria-label={dayTip(d)} onclick={() => askRestore(d.b!)}>
                <i style="height: {d.h}px"></i><span class="num">{d.label}</span>
              </button>
            {:else}
              <span class="hlday" class:thin={d.thinned} class:today={d.today} title={dayTip(d)} aria-label={dayTip(d)} role="img"><i class="miss"></i><span class="num">{d.label}</span></span>
            {/if}
          {/each}
        </div>
        <ul class="hlbks">
          {#each bks.slice(0, 2) as b (b.id)}
            {@render backupRow(b)}
          {/each}
        </ul>
        <p class="hllegend">{[anyHand ? WR.legendHand : '', anyNone ? WR.legendNone : '', anyThinned ? WR.legendThinned : ''].filter(Boolean).join(' ')}</p>
      {:else}
        <p class="hlnone pad hlnone1">{WH.noBackups} {WR.keptLine}</p>
      {/if}
      <div class="hlkeys">
        <button class="btn out k" disabled={!!busy} onclick={backupNow}><Icon name={busy === 'backup' ? 'loader-circle' : 'archive'} size={15} class={busy === 'backup' ? 'spin' : ''} />{busy === 'backup' ? WH.backingUp : WH.backupNow}</button>
        {#if bks.length > 2}<button class="lk k hlallb" onclick={() => (sheet = 'backups')}>{WR.allBackups(bks.length)}</button>{/if}
        {#if !app.client && !touch}<button class="lk k" onclick={fromFile}>{WH.fromFile}</button>{/if}
        <span class="sp"></span>
        <button class="lk red k" onclick={() => ((resetStep = 1), (sheet = 'reset'))}>{WH.resetKey}</button>
      </div>
    </div>

    <!-- Crashes, when there are any: one row per cause (16). -->
    {#if groups.length}
      <div class="hdr hlhdr">
        <h4 class="hd" tabindex="-1" bind:this={secCrashes}>{WR.crashHead}</h4>
        <button class="lk k hlclear" onclick={clearCrashes}>{WH.clear}</button>
      </div>
      <div class="card hlcr">
        <ul class="hlcgs">
          {#each groups as g (g.key)}
            {@const open = openCrash === g.key}
            <li class="hlcg" data-times={g.times.length}>
              <div class="hlcgr">
                <span class="hltile"><Icon name="circle-x" size={15} /></span>
                <span class="hlt">
                  <b>{g.says}</b>
                  <span class="hlw"><em>{g.app ? WH.crashApp : WH.crashEngine}</em> · {WR.times(g.times.length)} · {g.times.length > 1 ? WR.firstLast(dayIn(g.times[g.times.length - 1]), dayIn(g.times[0])) : dayIn(g.times[0])}</span>
                </span>
                <button class="lk k hldet" aria-expanded={open} onclick={() => (openCrash = open ? null : g.key)}>{open ? WR.hideDetails : WR.details}</button>
              </div>
              {#if open}
                <dl class="hldl">
                  <dt>{WR.itSaid}</dt><dd><code>{g.words}</code></dd>
                  {#if g.place}<dt>{WR.where}</dt><dd><code>{g.place}</code></dd>{/if}
                  {#if g.stack?.length}<dt>{WR.stack}</dt><dd><ol class="hlstack">{#each g.stack as f, i (i)}<li><code>{f}</code></li>{/each}</ol></dd>{/if}
                  {#if g.versions.length}<dt>{WR.buildHead(g.versions.length)}</dt><dd>{g.versions.join(', ')}</dd>{/if}
                  {#if g.times.length > 1}<dt>{WR.every}</dt><dd class="num">{g.times.slice(0, 6).map(day).join(' · ')}{g.times.length > 6 ? ` ${WR.more(g.times.length - 6)}` : ''}</dd>{/if}
                </dl>
              {/if}
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    <!-- Send a report -->
    <h4 class="hd">{WH.reportHead}</h4>
    <div class="card">
      <div class="hlrow">
        <span class="swt"><b>{WH.reportRow}</b><span>{WH.reportLine}</span></span>
        <button class="btn out k" onclick={() => (sheet = 'report')}><Icon name="file-text" size={15} />{WH.reportKey}</button>
      </div>
    </div>
  {/if}
</div>

{#snippet backupRow(b: BackupInfo)}
  <li class="hlb">
    <span class="hli"><Icon name="archive" size={15} /></span>
    <span class="hlt"><b class="num">{day(b.at)}</b><span class="hlw">{WH.why[b.why]} · {WH.counts(b.counts.projects, b.counts.threads)} · {size(b.bytes)}</span></span>
    <span class="hlbkeys">
      {#if !app.client && !touch}<button class="lk k" onclick={() => saveCopy(b)}>{WH.saveCopy}</button>{/if}
      <button class="btn out sm k" onclick={() => askRestore(b)}>{WH.restoreKey}</button>
    </span>
  </li>
{/snippet}

{#if sheet === 'report'}
  <HealthReport onClose={() => (sheet = null)} {crashes} />
{:else if sheet === 'restore' && look}
  <R9Sheet title={WH.restoreTitle} onClose={() => (sheet = null)} cls="hlsheet">
    <p class="hlq">{WH.restoreQ(daySay(look.backup.at))}</p>
    <div class="hlcmp">
      <div><span>{WH.inBackup}</span><b>{WH.counts(look.backup.counts.projects, look.backup.counts.threads)}</b><small>{WH.messages(look.backup.counts.messages)}</small></div>
      <Icon name="arrow-right" size={16} class="dim" />
      <div><span>{WH.hereNow}</span><b>{WH.counts(look.now.projects, look.now.threads)}</b><small>{WH.messages(look.now.messages)}</small></div>
    </div>
    <p class="hlp">{WH.restoreKept}</p>
    <p class="hlp">{WH.restoreStays}</p>
    <p class="hlp" class:warn={look.working > 0}>{WH.restarts(look.working)}</p>
    <div class="hlsk end">
      <button class="btn out k" onclick={() => (sheet = null)}>{WH.cancel}</button>
      <button class="btn pri k" onclick={restore}><Icon name="s9h-rotate" size={15} />{WH.restore}</button>
    </div>
  </R9Sheet>
{:else if sheet === 'reset'}
  <R9Sheet title={WH.resetTitle} onClose={() => (sheet = null)} cls="hlsheet">
    {#if resetStep === 1}
      <p class="hlq">{WH.resetLine}</p>
      <p class="hlp">{WH.resetBackup}</p>
      <p class="hlp" class:warn={st!.working > 0}>{WH.restarts(st?.working ?? 0)}</p>
      <div class="hlsk end">
        <button class="btn out k" onclick={() => (sheet = null)}>{WH.cancel}</button>
        <button class="btn danger k" onclick={() => (resetStep = 2)}>{WH.goOn}</button>
      </div>
    {:else}
      <p class="hlq sure" role="alert"><Icon name="s9h-alert" size={16} />{WH.resetSure}</p>
      <div class="hlsk end">
        <button class="btn out k" onclick={() => (sheet = null)}>{WH.cancel}</button>
        <button class="btn danger k" onclick={reset}>{WH.resetNow}</button>
      </div>
    {/if}
  </R9Sheet>
{:else if sheet === 'restart'}
  <R9Sheet title={WH.restartTitle} onClose={() => (sheet = null)} cls="hlsheet">
    <p class="hlq">{WH.restartQ(far)}</p>
    <p class="hlp" class:warn={(st?.working ?? 0) > 0}>{WH.restarts(st?.working ?? 0)}</p>
    <div class="hlsk end">
      <button class="btn out k" onclick={() => (sheet = null)}>{WH.cancel}</button>
      <button class="btn pri k" onclick={restart}><Icon name="s9h-rotate" size={15} />{WH.restartNow}</button>
    </div>
  </R9Sheet>
{:else if sheet === 'did' && st}
  <R9Sheet title={WR.historyTitle} onClose={() => (sheet = null)} wide cls="hlsheet hllist">
    {#if did.length}
      <div class="hldid"><ul>
        {#each did as d (d.id)}<li class:no={d.outcome === 'couldnt'}><time class="num">{day(d.at)}</time><span>{#if d.outcome === 'couldnt'}<em class="hlno">{WH.didCouldnt}</em>{/if}{d.words}</span></li>{/each}
      </ul></div>
    {/if}
    <div class="hl hlhistrc"><RecoveredList engine={recovered} {day} hideEmpty /></div>
  </R9Sheet>
{:else if sheet === 'term' && cli}
  <R9Sheet title={WH.termHead} onClose={() => (sheet = null)} cls="hlsheet hltermsheet">
    <div class="hlrow">
      <span class="hli" class:ok={cli.onPath}><Icon name="terminal" size={16} /></span>
      <span class="swt">
        <b>{cli.onPath ? WH.termOn : WH.termOff}</b>
        {#if cli.note}<span>{cli.note}</span>
        {:else if cli.onPath && cli.added && cli.file}<span>{WH.termDid(cli.file)}</span>
        {:else if !cli.onPath && cli.command}<span>{WH.termWill(cli.command, cli.lines ? cli.file : undefined)}</span>{/if}
      </span>
    </div>
    {#if !cli.onPath && cli.lines}<pre class="hlcode">{cli.lines}</pre>{/if}
    <div class="hltry"><span>{WH.termTry}</span><code>lumen status</code><code>lumen check</code><code>lumen "fix the tests"</code></div>
    <div class="hlsk end">
      <button class="btn out k" onclick={() => (sheet = null)}>{WH.close}</button>
      {#if cli.onPath && cli.added}
        <button class="btn out k" disabled={!!busy} onclick={() => setPath(false)}>{WH.termRemove}</button>
      {:else if !cli.onPath && !/Another program/.test(cli.note ?? '')}
        <button class="btn pri k" disabled={!!busy} onclick={() => setPath(true)}><Icon name="terminal" size={15} />{WH.termAdd}</button>
      {/if}
    </div>
  </R9Sheet>
{:else if sheet === 'backups'}
  <R9Sheet title={WH.backupsHead} onClose={() => (sheet = null)} wide cls="hlsheet hllist">
    <p class="hlp hlkept">{WR.keptNote}. {WR.keptLine}</p>
    <ul class="hlbks">{#each bks as b (b.id)}{@render backupRow(b)}{/each}</ul>
  </R9Sheet>
{/if}
