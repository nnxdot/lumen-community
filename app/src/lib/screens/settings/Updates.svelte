<script lang="ts">
  // About's Updates (docs/UPDATES.md): this build, what is out, the two settings and Check now on the computer
  // itself. A paired phone can also request a check on each computer.
  import { applyUpdate, machinesOf, there, verifyUpdate } from '../../agents-there/store.svelte';
  import { lumenItem } from '../../agents-there/rules';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { age } from '../../time';
  import { WU } from '../../words-updates';
  import { checkNow, download, readNow, restart, seen, setUpdates, ups, dontWait } from '../../state/updates.svelte';
  import RestartAsk from './RestartAsk.svelte';
  import UpdBar from '../../ui/UpdBar.svelte';
  import { lumenProgress } from '../../agents-there/progress';
  import { WR25F } from '../../words-r25-fix';
  import './updates.css';
  import UpdatesWait from '../../agents-there/UpdatesWait.svelte';

  // inHead (polish10-computer p11): About's head says the version, whether it is up to date and Check now, so this
  // card leaves them out and keeps what needs room: an offer, an error, what changed, the settings.
  // bare (round 23 settings, About as drawn): its parts as rows inside About's head card, not cards of their own.
  let { inHead = false, bare = false }: { inHead?: boolean; bare?: boolean } = $props();
  const app = useApp();
  const st = ups(app);
  readNow(app);
  const s = $derived(st.s);
  const here = $derived(!app.client);
  const self = $derived(app.machines.find((m) => m.self));
  const primary = $derived(machinesOf(app)[0]);
  const computer = $derived(self?.name ?? primary.name);
  const remote = $derived(app.client && !app.guest ? lumenItem(primary, s) : null);
  const verification = $derived(there(app).verifying[primary.id]);
  let requesting = $state(false);
  async function requestUpdate() {
    if (requesting || !remote || remote.working) return;
    requesting = true;
    try { await applyUpdate(app, remote); }
    finally { requesting = false; }
  }
  // The app on the computer that cannot install (a copy run from its folder): it says so, and offers nothing.
  const cannot = $derived(here && s?.carrier === 'app' && st.shell !== null && !st.shell.canUpdate && s.setUp);
  const busy = $derived(s?.phase === 'checking' || s?.phase === 'downloading' || s?.phase === 'installing');
  const ago = (at: number) => {
    const a = age(at, app.minute);
    return a === 'now' ? 'just now' : /^\d+[mhd]$/.test(a) ? `${a} ago` : `on ${a}`;
  };
  // With About's head saying the state, the card shows only when it has more to say than that.
  const quiet = $derived(inHead && !!s && s.setUp && !cannot && !s.wentBack && !s.changed && !s.offer && !s.stagedShare && !s.error && s.phase !== 'installing');
  // Round 25 (lane fix, item 3): a bar under a download, an install and a look, with the share where it is known.
  const pg = $derived(lumenProgress(s, { waiting: st.waiting }));
  const lines = (t: string) => t.split('\n').map((l) => l.trim()).filter(Boolean);
</script>

{#if s?.setUp}
  {#if !inHead}<h4 class="hd">{here ? WU.head : WU.phoneHead(computer)}</h4>{/if}
  <!-- Round 27 (lane updates, Sam's 59): while this device has put the updates off, until when, with Resume. -->
  <UpdatesWait {bare} />
  {#if !quiet}<div class="upd" class:card={!bare} class:ubare={bare} aria-live="polite">
    {#if !inHead}<p class="ul num">{WU.thisIs(s.version, s.build)}</p>{/if}
    {#if cannot}
      <p class="ust"><Icon name="info" size={14} /><span><b>{WU.cannot}</b>{WU.cannotText}</span></p>
    {:else}
      {#if s.wentBack}
        <p class="ust warn" role="status"><Icon name="circle-alert" size={14} /><span>{WU.wentBack(s.wentBack.from, s.wentBack.to)}</span>
          {#if here}<button class="btn out k" onclick={() => seen(app)}>{WU.gotIt}</button>{/if}</p>
      {/if}
      {#if s.changed}
        <div class="uchg">
          <p><b>{WU.whatChanged}</b><span class="num">{WU.updatedTo(s.changed.version, s.changed.build, s.changed.fromBuild)}</span></p>
          {#if lines(s.changed.notes).length}<ul>{#each lines(s.changed.notes) as l, i (i)}<li>{l}</li>{/each}</ul>{/if}
          {#if here}<div class="fl end"><button class="btn out k" onclick={() => seen(app)}>{WU.gotIt}</button></div>{/if}
        </div>
      {/if}

      {#if inHead && (s.phase === 'checking' || (!s.offer && !s.stagedShare && !s.error))}
        <!-- said in About's head -->
      {:else if s.phase === 'checking'}
        <p class="ust"><Icon name="refresh-cw" size={14} /><span>{WU.checking}</span></p>
        <div class="ubarw"><UpdBar label={WR25F.progressLabel(WU.head)} /></div>
      {:else if s.phase === 'installing'}
        <p class="ust"><Icon name="refresh-cw" size={14} /><span>{s.carrier === 'app' ? WU.installing : WU.installingEngine}</span></p>
        <div class="ubarw"><UpdBar label={WR25F.progressLabel(WU.head)} /></div>
      {:else if s.offer && s.phase === 'ready'}
        <div class="ust go">
          <Icon name="circle-check" size={14} />
          <span><b class="num">{WU.ready(s.offer.version, s.offer.build)}</b>{s.carrier === 'app' ? (here ? WU.readyText : WU.phoneReady(computer)) : here ? WU.installEngine(s.offer.version, s.offer.build) : WU.phoneEngineReady}</span>
        </div>
        {#if here && s.carrier === 'app'}
          {#if st.waiting}
            <div class="fl end"><span class="snote">{WU.waiting}</span><span class="sp"></span><button class="btn out k" onclick={() => dontWait(app)}>{WU.dontWait}</button></div>
          {:else}
            <div class="fl end"><span class="sp"></span><button class="btn pri k" onclick={() => restart(app)}><Icon name="refresh-cw" size={14} />{WU.restart}</button></div>
          {/if}
        {/if}
      {:else if s.offer && s.phase === 'downloading'}
        <p class="ust"><Icon name="arrow-down" size={14} /><span class="num">{WU.downloading(s.offer.version, s.offer.build)}{#if pg?.percent !== undefined}{` ${pg.percent}%`}{/if}</span></p>
        <div class="ubarw"><UpdBar percent={pg?.percent} label={WR25F.progressLabel(WU.head)} /></div>
      {:else if s.offer}
        <div class="ust">
          <Icon name="arrow-down" size={14} />
          <span><b class="num">{WU.available(s.offer.version, s.offer.build, s.offer.size)}</b>{#if s.offer.staged}{WU.availableStaged}{/if}</span>
        </div>
        {#if here}<div class="fl end"><span class="sp"></span><button class="btn out k" onclick={() => download(app)}><Icon name="arrow-down" size={14} />{s.carrier === 'app' ? WU.download : WU.install}</button></div>{/if}
      {:else if s.stagedShare}
        <p class="ust"><Icon name="clock" size={14} /><span>{WU.staged(s.stagedShare)}</span></p>
      {:else if !s.error}
        <p class="ust"><Icon name="circle-check" size={14} /><span>{WU.upToDate}</span></p>
      {/if}
      {#if s.offer?.notes}
        <details class="px-12 py-8 wrap-anywhere"><summary class="k">Build {s.offer.build} release notes</summary>
          <p class="whitespace-pre-wrap">{s.offer.notes}</p>
        </details>
      {/if}
      {#if s.error}
        <p class="ust bad" role="status"><Icon name="circle-alert" size={14} /><span><b>{WU.failed}</b>{s.error}</span></p>
      {/if}

      {#if !inHead || s.error}<div class="fl end ucheck">
        <span class="snote num">{s.checkedAt ? WU.checked(ago(s.checkedAt)) : WU.neverChecked}</span>
        <span class="sp"></span>
        {#if !app.guest}<button class="btn out k" disabled={busy || app.status !== 'open'} onclick={() => checkNow(app)}><Icon name="refresh-cw" size={14} />{s.error ? WU.tryAgain : WU.checkNow}</button>{/if}
      </div>{/if}
    {/if}
  </div>{/if}

  {#if !here && !app.guest}
    {#if verification?.status || pg?.stage === 'waiting'}
      <p class="snote" role="status">{verification?.status || pg?.words}</p>
    {/if}
    {#if verification?.timedOut}
      <div class="fl end ucheck"><span class="sp"></span>
        <button class="btn out k" disabled={app.status !== 'open'} onclick={() => verifyUpdate(app, primary.id, verification.build)}>{WU.checkOn(computer)}</button>
      </div>
    {:else if remote?.toBuild && !remote.working}
      <div class="fl end ucheck"><span class="sp"></span>
        <button class="btn pri k" disabled={requesting || app.status !== 'open'} aria-label={WU.updateOn(computer)} onclick={requestUpdate}>{remote.kind === 'app' ? WU.remoteUpdate : WU.install}</button>
      </div>
    {/if}
  {/if}
  {#if s.setUp && !cannot}
    <div class="uset" class:card={!bare} class:ubare={bare}>
      <button class="fl sw k" role="switch" aria-checked={s.auto} disabled={!here} onclick={() => setUpdates(app, { auto: !s.auto })}>
        <span class="bx" class:on={s.auto}>{#if s.auto}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WU.auto}</b><span>{s.carrier === 'app' ? WU.autoText : WU.autoEngine}</span></span>
      </button>
      <button class="fl sw k" role="switch" aria-checked={s.first} disabled={!here} onclick={() => setUpdates(app, { first: !s.first })}>
        <span class="bx" class:on={s.first}>{#if s.first}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WU.first}</b><span>{WU.firstText}</span></span>
      </button>
    </div>
  {/if}
  {#if !here}
    <p class="snote out">{WU.phoneSettings} {WU.phoneOwn}</p>
  {:else if s.carrier === 'engine'}
    <p class="snote out">{WU.lone}</p>
  {/if}
{/if}
{#if st.asking}<RestartAsk />{/if}
